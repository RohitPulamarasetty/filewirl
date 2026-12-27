//! `filewirl pdf` editing commands and their worker protocol.
use crate::{emit, safe_message, worker_gate};
use clap::{Args, Subcommand};
use filewirl_core::{
    Cancellation, Error, PdfEditAction, PdfEditInspectRequest, PdfEditOperation, PdfEditRequest,
    PdfEditTextRequest, PdfFieldValue, PdfImageSource, PdfImageWatermark, PdfItem, PdfPageSize,
    PdfRect, PdfRedactArea, PdfResizeFit, PdfResizeOrientation, PdfStampPosition, PdfTextFind,
    PdfTextKind, edit_pdf, inspect_pdf_edit, read_pdf_text,
};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf, process::ExitCode};

#[derive(Args)]
pub struct Output {
    /// Password that opens a protected input.
    #[arg(long)]
    password: Option<String>,
    #[arg(long)]
    output_dir: Option<PathBuf>,
    /// Output name without extension.
    #[arg(long)]
    name: Option<String>,
}

#[derive(Subcommand)]
pub enum EditCommand {
    /// List page sizes, form fields and whether the file is digitally signed.
    Fields {
        input: PathBuf,
        #[arg(long)]
        password: Option<String>,
    },
    /// Find text and report where it is: page and position of every match.
    Find {
        input: PathBuf,
        /// Words to find. Leave out with --kind email, phone or card.
        #[arg(default_value = "")]
        text: String,
        #[arg(long, value_parser = ["words", "email", "phone", "card"], default_value = "words")]
        kind: String,
        #[arg(long)]
        match_case: bool,
        #[arg(long)]
        whole_words: bool,
        #[arg(long)]
        password: Option<String>,
    },
    /// Fill form fields; --flatten makes them ordinary page content.
    Fill {
        input: PathBuf,
        /// `name=value`; repeat for more fields. `true`/`false` set checkboxes.
        #[arg(long = "set", value_parser = parse_value)]
        set: Vec<(String, PdfFieldValue)>,
        /// Values as a JSON object, such as '{"name":"Ada","agree":true}'.
        #[arg(long)]
        values: Option<String>,
        #[arg(long)]
        flatten: bool,
        #[command(flatten)]
        output: Output,
    },
    /// Add pictures, typed text, highlights, shapes and notes from a JSON list.
    ///
    /// Places a visual mark only; this is not a digital signature.
    Place {
        input: PathBuf,
        /// JSON array of items, as documented for the engine.
        #[arg(long)]
        items: String,
        #[command(flatten)]
        output: Output,
    },
    /// Put a faint picture on every page, or on the listed pages.
    ImageWatermark {
        input: PathBuf,
        /// PNG or JPEG.
        #[arg(long)]
        image: PathBuf,
        /// Width as a percentage of the page width, 5 to 100.
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u8).range(5..=100))]
        scale: u8,
        #[arg(long, default_value_t = 25, value_parser = clap::value_parser!(u8).range(5..=100))]
        opacity: u8,
        #[arg(long)]
        remove_white: bool,
        /// Pages, such as `1,3-5`; all by default.
        #[arg(long)]
        pages: Option<String>,
        #[command(flatten)]
        output: Output,
    },
    /// Permanently remove what is under marked areas. Marked pages become pictures.
    Redact {
        input: PathBuf,
        /// `PAGE:X,Y,WIDTH,HEIGHT` as percentages of the page from its top
        /// left. Repeat for more areas.
        #[arg(long = "area", required = true, value_parser = parse_area)]
        areas: Vec<PdfRedactArea>,
        /// Resolution of rebuilt pages, 100 to 300.
        #[arg(long, default_value_t = 200)]
        dpi: u16,
        /// Turn every page into a picture.
        #[arg(long)]
        every_page: bool,
        #[command(flatten)]
        output: Output,
    },
    /// Change page dimensions to a standard size.
    Resize {
        input: PathBuf,
        #[arg(long, value_parser = ["a3", "a4", "a5", "letter", "legal", "tabloid"])]
        size: String,
        #[arg(long, value_parser = ["auto", "portrait", "landscape"], default_value = "auto")]
        orientation: String,
        /// Cover the new page, cutting edges off, instead of fitting inside it.
        #[arg(long)]
        fill: bool,
        /// Pages, such as `1,3-5`; all by default.
        #[arg(long)]
        pages: Option<String>,
        #[command(flatten)]
        output: Output,
    },
}

fn parse_value(value: &str) -> Result<(String, PdfFieldValue), String> {
    let (name, value) = value.split_once('=').ok_or("use name=value")?;
    let value = match value {
        "true" => PdfFieldValue::Checked(true),
        "false" => PdfFieldValue::Checked(false),
        value => PdfFieldValue::Text(value.to_owned()),
    };
    Ok((name.to_owned(), value))
}

fn parse_area(value: &str) -> Result<PdfRedactArea, String> {
    let bad = || "use PAGE:X,Y,WIDTH,HEIGHT in percent of the page".to_string();
    let (page, rect) = value.split_once(':').ok_or_else(bad)?;
    let values = rect
        .split(',')
        .map(|v| v.trim().parse::<f32>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| bad())?;
    let &[x, y, width, height] = values.as_slice() else {
        return Err(bad());
    };
    Ok(PdfRedactArea {
        page: page.trim().parse().map_err(|_| bad())?,
        rect: PdfRect {
            x: x / 100.,
            y: y / 100.,
            width: width / 100.,
            height: height / 100.,
        },
    })
}

fn ranges(pages: &Option<String>) -> Result<Vec<[u32; 2]>, String> {
    Ok(pages
        .as_deref()
        .map(crate::pdf::parse_pages)
        .transpose()?
        .unwrap_or_default()
        .iter()
        .map(|run| [run.1, run.2])
        .collect())
}

fn fail(error: &Error) -> ExitCode {
    emit(&json!({"error":error.code(),"message":safe_message(error)}));
    ExitCode::FAILURE
}

fn request(input: PathBuf, output: Output, action: PdfEditAction) -> PdfEditRequest {
    let mut request = PdfEditRequest::new(input, action);
    request.password = output.password;
    request.output_dir = output.output_dir;
    request.name = output.name;
    request
}

fn build(command: EditCommand) -> Result<PdfEditRequest, String> {
    Ok(match command {
        EditCommand::Fields { .. } | EditCommand::Find { .. } => {
            unreachable!("handled by the caller")
        }
        EditCommand::Fill {
            input,
            set,
            values,
            flatten,
            output,
        } => {
            let mut all: BTreeMap<String, PdfFieldValue> = values
                .map(|v| serde_json::from_str(&v))
                .transpose()
                .map_err(|_| "--values needs a JSON object of field values.")?
                .unwrap_or_default();
            all.extend(set);
            request(
                input,
                output,
                PdfEditAction::FillForm {
                    values: all,
                    flatten,
                },
            )
        }
        EditCommand::Place {
            input,
            items,
            output,
        } => {
            let items: Vec<PdfItem> = serde_json::from_str(&items)
                .map_err(|e| format!("--items isn't a valid item list: {e}"))?;
            request(input, output, PdfEditAction::Place { items })
        }
        EditCommand::ImageWatermark {
            input,
            image,
            scale,
            opacity,
            remove_white,
            pages,
            output,
        } => request(
            input,
            output,
            PdfEditAction::ImageWatermark(PdfImageWatermark {
                source: PdfImageSource::Path(image),
                scale: f32::from(scale) / 100.,
                opacity: f32::from(opacity) / 100.,
                position: PdfStampPosition::Center,
                remove_white,
                pages: ranges(&pages)?,
            }),
        ),
        EditCommand::Redact {
            input,
            areas,
            dpi,
            every_page,
            output,
        } => request(
            input,
            output,
            PdfEditAction::Redact {
                areas,
                dpi,
                color: [0, 0, 0],
                every_page,
            },
        ),
        EditCommand::Resize {
            input,
            size,
            orientation,
            fill,
            pages,
            output,
        } => {
            let size = match size.as_str() {
                "a3" => PdfPageSize::A3,
                "a4" => PdfPageSize::A4,
                "a5" => PdfPageSize::A5,
                "legal" => PdfPageSize::Legal,
                "tabloid" => PdfPageSize::Tabloid,
                _ => PdfPageSize::Letter,
            };
            let orientation = match orientation.as_str() {
                "portrait" => PdfResizeOrientation::Portrait,
                "landscape" => PdfResizeOrientation::Landscape,
                _ => PdfResizeOrientation::Auto,
            };
            request(
                input,
                output,
                PdfEditAction::Resize {
                    size,
                    orientation,
                    fit: if fill {
                        PdfResizeFit::Fill
                    } else {
                        PdfResizeFit::Fit
                    },
                    pages: ranges(&pages)?,
                },
            )
        }
    })
}

pub fn run(command: EditCommand, cancel: &Cancellation) -> ExitCode {
    if let EditCommand::Find {
        input,
        text,
        kind,
        match_case,
        whole_words,
        password,
    } = command
    {
        let request = PdfEditTextRequest {
            protocol: 1,
            operation: PdfEditOperation::PdfEditText,
            input,
            password,
            page: None,
            find: Some(PdfTextFind {
                kind: match kind.as_str() {
                    "email" => PdfTextKind::Email,
                    "phone" => PdfTextKind::Phone,
                    "card" => PdfTextKind::Card,
                    _ => PdfTextKind::Words,
                },
                query: text,
                match_case,
                whole_words,
            }),
        };
        return match read_pdf_text(&request, cancel) {
            Ok(found) => {
                emit(&json!(found));
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        };
    }
    if let EditCommand::Fields { input, password } = command {
        let request = PdfEditInspectRequest {
            protocol: 1,
            operation: PdfEditOperation::PdfEditInspect,
            input,
            password,
        };
        return match inspect_pdf_edit(&request, cancel) {
            Ok(info) => {
                emit(&json!(info));
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        };
    }
    let request = match build(command) {
        Ok(request) => request,
        Err(message) => {
            emit(&json!({"error":"invalid_options","message":safe_message(message)}));
            return ExitCode::FAILURE;
        }
    };
    match edit_pdf(&request, cancel, &|_| {}) {
        Ok(result) => {
            emit(&json!(result));
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error),
    }
}

/// Runs one `pdf_edit`, `pdf_edit_inspect` or `pdf_edit_text` worker request.
pub fn worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let failed = |error: &str, message: String| {
        emit(&json!({"protocol":1,"event":"failed","error":error,"message":message}));
        ExitCode::FAILURE
    };
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let edit = serde_json::from_slice::<PdfEditRequest>(bytes).ok();
    let line = if edit.is_some() {
        worker_gate::acquire
    } else {
        worker_gate::acquire_reading
    };
    let _lease = match line(cancel) {
        Ok(lease) => lease,
        Err(error) => return failed(error.code(), safe_message(&error)),
    };
    let result = if let Some(request) = edit {
        edit_pdf(&request, cancel, &|p| {
            emit(&json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}));
        })
        .map(|r| json!(r))
    } else if let Ok(request) = serde_json::from_slice::<PdfEditInspectRequest>(bytes) {
        inspect_pdf_edit(&request, cancel).map(|r| json!(r))
    } else if let Ok(request) = serde_json::from_slice::<PdfEditTextRequest>(bytes) {
        read_pdf_text(&request, cancel).map(|r| json!(r))
    } else {
        return failed(
            "invalid_request",
            "Expected a typed PDF edit request.".into(),
        );
    };
    match result {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => failed(error.code(), safe_message(&error)),
    }
}
