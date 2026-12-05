use symphonia::core::codecs::registry::CodecRegistry;

pub struct Codecs {
    pub(super) registry: CodecRegistry,
}

impl Default for Codecs {
    fn default() -> Self {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        Self { registry }
    }
}
