//! Shipped tool discovery. Processing admission remains specific to each engine.
use crate::{Format, ImageInfo};
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
pub struct ToolCapability {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    pub icon: &'static str,
    pub keywords: &'static str,
    pub input_formats: Vec<&'static str>,
    pub animation: &'static str,
}
pub fn tool_capabilities() -> Vec<ToolCapability> {
    // Platform-neutral: the registry is shared by every build. Engines report
    // a missing platform codec when a file is opened.
    let inputs = Format::INPUTS
        .iter()
        .map(|f| match f {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Ico => "ico",
            Format::Gif => "gif",
            Format::Svg => "svg",
            Format::Avif => "avif",
            Format::Jxl => "jxl",
            Format::Jp2 => "jp2",
            Format::Heif => "heic",
        })
        .collect::<Vec<_>>();
    let records = [
        (
            "convert",
            "Convert images",
            "Save images in another format.",
            "Convert",
            "convert",
            "jpg jpeg png webp tiff tif bmp ico gif svg format conversion",
        ),
        (
            "compress",
            "Compress images",
            "Choose quality or a measured file-size limit.",
            "Optimise",
            "compress",
            "smaller size compression 100kb 200kb 500kb 1mb quality jpeg webp png",
        ),
        (
            "resize",
            "Resize images",
            "Change dimensions while keeping proportions.",
            "Edit",
            "resize",
            "width height dimensions percentage scale enlarge",
        ),
        (
            "crop",
            "Crop images",
            "Keep the part you want with a visual crop.",
            "Edit",
            "crop",
            "cut trim rectangle aspect ratio",
        ),
        (
            "rotate",
            "Rotate and flip",
            "Turn images or mirror them.",
            "Edit",
            "rotate",
            "rotation clockwise counterclockwise horizontal vertical",
        ),
        (
            "adjust",
            "Adjust colours",
            "Change exposure, contrast and saturation.",
            "Edit",
            "adjust",
            "photo editor grayscale exposure contrast saturation colour color",
        ),
        (
            "enhance",
            "Enhance images",
            "Sharpen, reduce noise and fix flat, dull photos.",
            "Edit",
            "enhance",
            "sharpen sharper crisp clear clearer clarity blurry denoise noise grain grainy auto levels auto enhance improve fix dull flat photo quality",
        ),
        (
            "watermark",
            "Watermark images",
            "Add text or a logo to a batch.",
            "Privacy",
            "watermark",
            "branding overlay text logo opacity",
        ),
        (
            "canvas",
            "Canvas and borders",
            "Add padding, backgrounds or a border.",
            "Create",
            "canvas",
            "padding border frame background canvas",
        ),
        (
            "metadata",
            "Image metadata",
            "Inspect EXIF/GPS or remove it from new copies.",
            "Privacy",
            "metadata",
            "privacy exif gps camera copyright metadata remove",
        ),
        (
            "redact",
            "Blur and redact",
            "Pixelate, blur or black out faces, plates and text for good.",
            "Privacy",
            "redact",
            "privacy blur pixelate redact hide censor mosaic face licence license number plate text black out anonymise anonymize",
        ),
        (
            "palette",
            "Extract colours",
            "Find dominant colours without changing a file.",
            "Create",
            "palette",
            "palette dominant colors colours hex",
        ),
        (
            "icons",
            "Create icons",
            "Build ICO files with multiple sizes.",
            "Create",
            "icons",
            "favicon ico app icons resolutions",
        ),
        (
            "combine",
            "Combine images",
            "Join images in a row, column, grid or labelled contact sheet.",
            "Create",
            "combine",
            "combine merge join stitch append side by side horizontal vertical stack grid collage contact sheet montage tile panorama photos together",
        ),
        (
            "split",
            "Split image",
            "Cut one image into a grid or fixed-size tiles in a new folder.",
            "Create",
            "split",
            "split cut slice divide chop crop into tiles grid pieces parts squares carousel panorama instagram grid sprite",
        ),
        (
            "images-pdf",
            "Images to PDF",
            "Arrange mixed images into one document or separate PDFs.",
            "Create",
            "pdf",
            "document pages pdf print combine merge images to pdf",
        ),
        (
            "animation",
            "Extract GIF frames",
            "Save one frame or a complete frame collection.",
            "Create",
            "frames",
            "animated gif animation frame extraction",
        ),
        (
            "pdf-organize",
            "Organise PDF pages",
            "Reorder, rotate, repeat or delete pages.",
            "PDF",
            "pdf-pages",
            "pdf pages reorder rearrange sort delete remove rotate arrange organize organise",
        ),
        (
            "pdf-merge",
            "Merge PDFs",
            "Combine PDFs into one document in any order.",
            "PDF",
            "pdf-merge",
            "pdf merge combine join append documents",
        ),
        (
            "pdf-split",
            "Split PDF",
            "Save every page, every few pages or chosen ranges as new PDFs.",
            "PDF",
            "pdf-split",
            "pdf split separate divide break pages ranges",
        ),
        (
            "pdf-images",
            "PDF to images",
            "Save pages as PNG or JPEG pictures at the resolution you choose.",
            "PDF",
            "pdf-images",
            "pdf to images pictures png jpg jpeg export pages render rasterise rasterize convert screenshot",
        ),
        (
            "pdf-extract",
            "Extract PDF pages",
            "Pick pages and save them as a new PDF.",
            "PDF",
            "pdf-extract",
            "pdf extract select pick copy pages subset",
        ),
        (
            "pdf-rotate",
            "Rotate PDF",
            "Turn all pages or only the ones you choose.",
            "PDF",
            "rotate",
            "pdf rotate turn landscape portrait sideways upside down",
        ),
        (
            "pdf-compress",
            "Compress PDF",
            "Shrink pictures and repack the file, with a lossless option.",
            "PDF",
            "compress",
            "pdf compress smaller reduce size optimise optimize lossless",
        ),
        (
            "pdf-properties",
            "PDF properties",
            "Edit or remove the title, author and other details.",
            "PDF",
            "metadata",
            "pdf metadata properties title author subject keywords remove privacy information",
        ),
        (
            "pdf-protect",
            "Protect PDF",
            "Add a password that's needed to open the file.",
            "PDF",
            "lock",
            "pdf protect password encrypt lock secure aes permissions",
        ),
        (
            "pdf-unlock",
            "Unlock PDF",
            "Save a copy without its password, using the password you know.",
            "PDF",
            "unlock",
            "pdf unlock remove password decrypt open protected",
        ),
        (
            "checksum",
            "Verify a file",
            "Calculate SHA-256 and compare an expected hash.",
            "Utilities",
            "checksum",
            "integrity checksum sha256 hash verify",
        ),
    ];
    records
        .into_iter()
        .map(
            |(id, title, description, group, icon, keywords)| ToolCapability {
                id,
                title,
                description,
                group,
                icon,
                keywords,
                input_formats: match id {
                    "animation" => vec!["gif"],
                    "checksum" => vec!["any_regular_file"],
                    id if id.starts_with("pdf-") => vec!["pdf"],
                    _ => inputs.clone(),
                },
                animation: if id == "animation" {
                    "gif_frames"
                } else if id == "checksum" || id.starts_with("pdf-") {
                    "any"
                } else {
                    "static_only"
                },
            },
        )
        .collect()
}
pub fn compatible_tools(infos: &[ImageInfo]) -> Vec<ToolCapability> {
    tool_capabilities()
        .into_iter()
        .filter(|t| match t.id {
            "checksum" => true,
            "animation" => false,
            id if id.starts_with("pdf-") => false,
            "resize" | "adjust" | "enhance" | "canvas" | "watermark" | "palette" | "icons"
            | "images-pdf" | "combine" | "split" => {
                !infos.is_empty() && infos.iter().all(|i| i.colour_editable)
            }
            _ => !infos.is_empty(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatibility_filters_profile_dependent_routes_and_static_animation() {
        let mut info = ImageInfo {
            format: Format::Png,
            width: 40,
            height: 20,
            bytes: 200,
            has_alpha: true,
            has_icc_profile: false,
            colour_editable: true,
            orientation_normalized: false,
            icon_images: Vec::new(),
        };
        let ids = |infos: &[ImageInfo]| {
            compatible_tools(infos)
                .into_iter()
                .map(|t| t.id)
                .collect::<Vec<_>>()
        };
        assert!(ids(&[info.clone()]).contains(&"images-pdf"));
        assert!(!ids(&[info.clone()]).contains(&"animation"));
        info.colour_editable = false;
        let filtered = ids(&[info]);
        for id in [
            "images-pdf",
            "combine",
            "split",
            "adjust",
            "resize",
            "watermark",
            "palette",
        ] {
            assert!(!filtered.contains(&id));
        }
        assert!(filtered.contains(&"convert"));
        assert_eq!(ids(&[]), vec!["checksum"]);
        assert!(!filtered.iter().any(|id| id.starts_with("pdf-")));
        let tools = tool_capabilities();
        let unique = tools
            .iter()
            .map(|t| t.id)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), tools.len());
        assert!(tools.iter().all(|t| !t.input_formats.contains(&"raw")));
        // Decoded modern formats reach the pixel tools. AVIF and JPEG XL are
        // also encoded everywhere, HEIC where the system encoder exists;
        // JPEG 2000 stays input-only.
        let convert = tools.iter().find(|t| t.id == "convert").unwrap();
        for format in ["avif", "jxl", "jp2", "heic"] {
            assert!(convert.input_formats.contains(&format));
        }
        for capability in crate::capabilities() {
            assert_ne!(capability.output_format, Format::Jp2);
            assert!(capability.input_formats.contains(&Format::Avif));
        }
        assert!(
            crate::capabilities()
                .iter()
                .filter(|c| matches!(c.output_format, Format::Avif | Format::Jxl))
                .count()
                == 2
        );
        assert_eq!(
            crate::capabilities()
                .iter()
                .any(|c| c.output_format == Format::Heif),
            crate::system_codec::heif_encode_available()
        );
    }
}
