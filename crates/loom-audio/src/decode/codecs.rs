use symphonia::core::codecs::registry::CodecRegistry;
use symphonia_adapter_libopus::OpusDecoder;

pub struct Codecs {
    pub(super) registry: CodecRegistry,
}

impl Default for Codecs {
    fn default() -> Self {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder::<OpusDecoder>();
        Self { registry }
    }
}
