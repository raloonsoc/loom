use loom_domain::AudioCodec;
use symphonia::core::codecs::audio::AudioCodecId;
use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AAC, CODEC_ID_ALAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_PCM_F32LE,
    CODEC_ID_PCM_S16BE, CODEC_ID_PCM_S16LE, CODEC_ID_PCM_S24BE, CODEC_ID_PCM_S24LE,
    CODEC_ID_PCM_S32LE, CODEC_ID_PCM_U8, CODEC_ID_VORBIS,
};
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

impl Codecs {
    #[must_use]
    pub fn decodable(&self) -> Vec<AudioCodec> {
        AudioCodec::ALL
            .into_iter()
            .filter(|codec| self.registry.get_audio_decoder(codec_id(*codec)).is_some())
            .collect()
    }
}

const PCM_CODEC_IDS: [AudioCodecId; 7] = [
    CODEC_ID_PCM_S16LE,
    CODEC_ID_PCM_S16BE,
    CODEC_ID_PCM_S24LE,
    CODEC_ID_PCM_S24BE,
    CODEC_ID_PCM_S32LE,
    CODEC_ID_PCM_F32LE,
    CODEC_ID_PCM_U8,
];

pub(super) fn audio_codec(id: AudioCodecId) -> Option<AudioCodec> {
    if PCM_CODEC_IDS.contains(&id) {
        return Some(AudioCodec::Pcm);
    }
    AudioCodec::ALL
        .into_iter()
        .find(|codec| codec_id(*codec) == id)
}

const fn codec_id(codec: AudioCodec) -> AudioCodecId {
    match codec {
        AudioCodec::Mp3 => CODEC_ID_MP3,
        AudioCodec::Flac => CODEC_ID_FLAC,
        AudioCodec::Aac => CODEC_ID_AAC,
        AudioCodec::Alac => CODEC_ID_ALAC,
        AudioCodec::Vorbis => CODEC_ID_VORBIS,
        AudioCodec::Opus => CODEC_ID_OPUS,
        AudioCodec::Pcm => CODEC_ID_PCM_S16LE,
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::AudioCodec;
    use symphonia::core::codecs::registry::CodecRegistry;

    use super::Codecs;

    #[test]
    fn declares_every_codec_the_default_registry_decodes() {
        assert_eq!(Codecs::default().decodable(), AudioCodec::ALL);
    }

    #[test]
    fn declares_no_codec_without_a_registered_decoder() {
        let empty = Codecs {
            registry: CodecRegistry::new(),
        };

        assert_eq!(empty.decodable(), []);
    }
}
