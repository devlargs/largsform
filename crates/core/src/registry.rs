//! The conversion registry (Constitution III): every registered decoder × encoder pair except
//! same-format pairs becomes a [`PipelineConverter`]. The UI discovers targets from here, never
//! from hard-coded lists.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use crate::converter::{Converter, Decoder, Encoder, NoticeKind, OptionKind, PipelineConverter};
use crate::format::Format;

/// What converting one input format to one output format involves (data-model `Capability`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub output: Format,
    pub options: Vec<OptionKind>,
    /// Notices that always apply to this pair. Source-dependent notices (e.g. transparency
    /// flattened) are added per file by [`Registry::notices_for`].
    pub notices: Vec<NoticeKind>,
}

/// Facts about a source that affect which notices apply.
#[derive(Debug, Clone, Copy, Default)]
pub struct SourceTraits {
    pub has_alpha: bool,
    pub multi_frame: bool,
    pub photographic: bool,
}

pub struct Registry {
    decoders: BTreeMap<Format, Arc<dyn Decoder>>,
    encoders: BTreeMap<Format, Arc<dyn Encoder>>,
    converters: BTreeMap<(Format, Format), PipelineConverter>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// Registers every available decoder and encoder.
    pub fn new() -> Self {
        Self::with(crate::decode::all(), crate::encode::all())
    }

    /// Builds a registry from explicit decoders and encoders (used by tests).
    pub fn with(decoders: Vec<Arc<dyn Decoder>>, encoders: Vec<Arc<dyn Encoder>>) -> Self {
        let decoders: BTreeMap<_, _> = decoders.into_iter().map(|d| (d.format(), d)).collect();
        let encoders: BTreeMap<_, _> = encoders.into_iter().map(|e| (e.format(), e)).collect();
        let mut converters = BTreeMap::new();
        for (inp, d) in &decoders {
            for (out, e) in &encoders {
                if inp != out {
                    converters.insert((*inp, *out), PipelineConverter::new(d.clone(), e.clone()));
                }
            }
        }
        Self {
            decoders,
            encoders,
            converters,
        }
    }

    pub fn converter(&self, input: Format, output: Format) -> Option<&dyn Converter> {
        self.converters
            .get(&(input, output))
            .map(|c| c as &dyn Converter)
    }

    pub fn pipeline(&self, input: Format, output: Format) -> Option<&PipelineConverter> {
        self.converters.get(&(input, output))
    }

    pub fn decoder(&self, format: Format) -> Option<&Arc<dyn Decoder>> {
        self.decoders.get(&format)
    }

    pub fn encoder(&self, format: Format) -> Option<&Arc<dyn Encoder>> {
        self.encoders.get(&format)
    }

    /// All registered `(input, output)` pairs.
    pub fn pairs(&self) -> impl Iterator<Item = (Format, Format)> + '_ {
        self.converters.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.converters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.converters.is_empty()
    }

    pub fn can_read(&self, format: Format) -> bool {
        self.decoders.contains_key(&format)
    }

    /// Every output `input` can convert to (all registered outputs except its own format).
    pub fn targets_for(&self, input: Format) -> Vec<Capability> {
        self.converters
            .keys()
            .filter(|(i, _)| *i == input)
            .map(|&(i, o)| Capability {
                output: o,
                options: options_for(i, o),
                notices: fixed_notices(o),
            })
            .collect()
    }

    /// Pair notices plus notices that depend on the particular source.
    pub fn notices_for(&self, input: Format, output: Format, t: SourceTraits) -> Vec<NoticeKind> {
        let mut n = fixed_notices(output);
        if t.has_alpha && !output.supports_alpha() {
            n.push(NoticeKind::TransparencyFlattened);
        }
        if t.multi_frame {
            n.push(match input {
                Format::Gif | Format::Webp => NoticeKind::FirstFrameOnly,
                _ => NoticeKind::FirstImageOnly,
            });
        }
        if t.photographic && output == Format::Svg {
            n.push(NoticeKind::StylizedTrace);
        }
        n
    }
}

/// Options that apply to a pair (data-model `Capability.options`).
pub fn options_for(input: Format, output: Format) -> Vec<OptionKind> {
    let mut o = Vec::new();
    if output.is_lossy_output() {
        o.push(OptionKind::Quality);
    }
    if input == Format::Pdf {
        o.push(OptionKind::PdfDpi);
    }
    if input == Format::Svg {
        o.push(OptionKind::SvgScale);
    }
    if output == Format::Pdf {
        o.push(OptionKind::PdfLayout);
    }
    o
}

fn fixed_notices(output: Format) -> Vec<NoticeKind> {
    if matches!(output, Format::Ico | Format::Svg) {
        vec![NoticeKind::MetadataDropped]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_per_pair() {
        assert_eq!(
            options_for(Format::Heic, Format::Jpeg),
            vec![OptionKind::Quality]
        );
        assert_eq!(
            options_for(Format::Pdf, Format::Png),
            vec![OptionKind::PdfDpi]
        );
        assert_eq!(
            options_for(Format::Svg, Format::Webp),
            vec![OptionKind::Quality, OptionKind::SvgScale]
        );
        assert_eq!(
            options_for(Format::Png, Format::Pdf),
            vec![OptionKind::PdfLayout]
        );
    }

    #[test]
    fn source_notices() {
        let r = Registry::with(Vec::new(), Vec::new());
        let t = SourceTraits {
            has_alpha: true,
            multi_frame: true,
            photographic: true,
        };
        let n = r.notices_for(Format::Gif, Format::Jpeg, t);
        assert!(n.contains(&NoticeKind::TransparencyFlattened));
        assert!(n.contains(&NoticeKind::FirstFrameOnly));
        let n = r.notices_for(Format::Jpeg, Format::Svg, t);
        assert!(n.contains(&NoticeKind::StylizedTrace));
        assert!(n.contains(&NoticeKind::MetadataDropped));
    }
}
