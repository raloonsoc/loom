use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rune::image::encode_png_rgba8;
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};

use super::samples::Samples;
use super::{Backstage, Failure, Motion, SCENES, Scene, WHEEL_STEP, scroll};
use crate::shell::Shell;

const ROUNDS: usize = 3;
const FRAMES: usize = 90;
const FEWEST_TIMED_FRAMES: usize = 80;
const WARM_UP_FRAMES: usize = 60;
const FRAMES_PER_SECOND: u32 = 120;
const BUSY_COMPUTER: &str = "The rounds are more than 10 % apart: something else is using the graphics card. Measure again.";
const SCREENS: [Screen; 2] = [
    Screen {
        size: (1440.0, 900.0),
        scale: 2.0,
    },
    Screen {
        size: (1920.0, 1080.0),
        scale: 1.0,
    },
];

#[derive(Clone, Copy)]
struct Screen {
    size: (f32, f32),
    scale: f32,
}

impl Screen {
    fn name(self) -> String {
        format!("{}x{}@{}x", self.size.0, self.size.1, self.scale)
    }
}

struct Bench {
    scene: Scene,
    stepper: HeadlessStepper<Shell>,
    backstage: Backstage,
    costs: Vec<Cost>,
}

struct Cost {
    motion: Motion,
    gpu: Samples,
    cpu: Samples,
}

impl Bench {
    fn new(scene: Scene, screen: Screen) -> Result<Self, Failure> {
        let mut stage = scene.stage()?;
        let config = HeadlessStepperConfig::default()
            .size(screen.size.0, screen.size.1)
            .scale(screen.scale)
            .dark(true);
        let mut stepper = HeadlessStepper::new(stage.app, config)?;
        stage.backstage.open(&mut stepper)?;
        Ok(Self {
            scene,
            stepper,
            backstage: stage.backstage,
            costs: scene
                .motions
                .iter()
                .map(|motion| Cost {
                    motion: *motion,
                    gpu: Samples::default(),
                    cpu: Samples::default(),
                })
                .collect(),
        })
    }

    fn warm_up(&mut self) -> Result<(), Failure> {
        for _ in 0..WARM_UP_FRAMES {
            self.frame()?;
        }
        Ok(())
    }

    fn frame(&mut self) -> Result<(Option<f64>, f64), Failure> {
        let time = Duration::from_secs(1) / FRAMES_PER_SECOND;
        self.backstage.pass(self.stepper.runtime_mut(), time);
        let timings = self.stepper.step_by(time.as_secs_f64())?;
        Ok((timings.gpu_ms, timings.total_cpu_ms()))
    }

    fn round(&mut self, screen: Screen) -> Result<(), Failure> {
        for index in 0..self.costs.len() {
            self.costs[index].gpu.begin_round();
            self.costs[index].cpu.begin_round();
            for frame in 0..FRAMES {
                if self.costs[index].motion == Motion::Scrolling {
                    let by = if frame < FRAMES / 2 {
                        -WHEEL_STEP
                    } else {
                        WHEEL_STEP
                    };
                    scroll(self.stepper.runtime_mut(), screen.size, by);
                }
                let (gpu, cpu) = self.frame()?;
                self.costs[index].gpu.push_timed(gpu);
                self.costs[index].cpu.push(cpu);
            }
            let timed = self.costs[index].gpu.frames_in_last_round();
            if timed < FEWEST_TIMED_FRAMES {
                return Err(
                    format!("the graphics card timed only {timed} of {FRAMES} frames").into(),
                );
            }
        }
        Ok(())
    }

    fn save_picture(&mut self, screen: Screen) -> Result<(), Failure> {
        let frame = self.stepper.read_rgba_buffer()?;
        let folder = pictures().join(screen.name());
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join(format!("{}.png", self.scene.name)),
            encode_png_rgba8(frame.width, frame.height, &frame.bytes)?,
        )?;
        Ok(())
    }

    fn is_steady(&self) -> bool {
        self.costs.iter().all(|cost| cost.gpu.is_steady())
    }

    fn report(&self, screen: Screen, out: &mut impl Write) -> io::Result<()> {
        for cost in &self.costs {
            writeln!(
                out,
                "| {} | {:?} | {} | {:.2} | {:.2} | {:.0} % | {:.2} | {:.2} |",
                self.scene.name,
                cost.motion,
                screen.name(),
                cost.gpu.median(),
                cost.gpu.nearly_all(),
                cost.gpu.spread() * 100.0,
                cost.cpu.median(),
                cost.cpu.nearly_all(),
            )?;
        }
        Ok(())
    }
}

fn pictures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target")
        .join("frame-cost")
}

#[test]
#[ignore = "takes a minute and its result depends on the computer, run it with `just frame-cost`"]
fn print_what_each_screen_costs() -> Result<(), Failure> {
    let mut out = io::stderr().lock();
    writeln!(
        out,
        "\n| Scene | Motion | Window | GPU ms | GPU p95 | Between rounds | CPU ms | CPU p95 |\n|---|---|---|---|---|---|---|---|"
    )?;
    let mut steady = true;
    for screen in SCREENS {
        let mut benches = SCENES
            .iter()
            .map(|scene| Bench::new(*scene, screen))
            .collect::<Result<Vec<_>, _>>()?;
        for bench in &mut benches {
            bench.warm_up()?;
            bench.save_picture(screen)?;
        }
        for _ in 0..ROUNDS {
            for bench in &mut benches {
                bench.round(screen)?;
            }
        }
        for bench in &benches {
            bench.report(screen, &mut out)?;
            steady &= bench.is_steady();
        }
    }
    if !steady {
        writeln!(out, "\n{BUSY_COMPUTER}")?;
    }
    Ok(())
}
