//! Dialogs shown while a resource is being installed. All of them share the identifier, so each one
//! replaces the previous one.

use seelen_core::resource::{CssStyles, Dialog, DialogContent, Resource};
use uuid::Uuid;

pub fn installing(id: Uuid) -> Dialog {
    Dialog {
        identifier: id,
        title: title("TbPackageImport", "blue-800", t!("resource.installing")),
        content: vec![
            text(t!("resource.installing_body")),
            DialogContent::Loader {
                styles: Some(CssStyles::new().add("marginTop", "12px")),
            },
        ],
        ..Default::default()
    }
}

/// `enable_event` is emitted when the user asks to start using the resource.
pub fn installed(id: Uuid, resource: &Resource, locale: &str, enable_event: &str) -> Dialog {
    let image_styles = CssStyles::new()
        .add("width", "90px")
        .add("minWidth", "90px")
        .add("height", "90px")
        .add("borderRadius", "14px")
        .add("backgroundColor", "var(--color-gray-200)")
        .add("display", "flex")
        .add("alignItems", "center")
        .add("justifyContent", "center");

    let image = if let Some(url) = &resource.metadata.portrait {
        DialogContent::Image {
            href: url.clone(),
            styles: Some(image_styles),
        }
    } else {
        DialogContent::Icon {
            name: "GrStatusUnknown".to_string(),
            styles: Some(image_styles),
        }
    };

    Dialog {
        identifier: id,
        width: 500.0,
        height: 280.0,
        title: title("GrCircleInformation", "blue-900", t!("resource.added")),
        content: vec![DialogContent::Group {
            items: vec![
                image,
                DialogContent::Group {
                    items: vec![
                        DialogContent::Text {
                            value: resource.metadata.display_name.get(locale).to_owned(),
                            styles: Some(
                                CssStyles::new()
                                    .add("fontWeight", "bold")
                                    .add("fontSize", "2rem")
                                    .add("lineHeight", "1.2em"),
                            ),
                        },
                        text(resource.metadata.description.get(locale)),
                    ],
                    styles: Some(CssStyles::new().add("flexDirection", "column")),
                },
            ],
            styles: None,
        }],
        footer: vec![DialogContent::Button {
            skin: Some("solid".to_string()),
            inner: vec![text(t!("resource.enable"))],
            on_click: enable_event.to_string(),
            styles: None,
        }],
    }
}

pub fn failed(id: Uuid, reason: &str) -> Dialog {
    Dialog {
        identifier: id,
        title: title(
            "BiSolidError",
            "red-600",
            t!("resource.install_failed_title"),
        ),
        content: vec![
            text(t!("resource.install_failed_body")),
            DialogContent::Text {
                value: reason.to_string(),
                styles: Some(
                    CssStyles::new()
                        .add("color", "var(--color-gray-600)")
                        .add("marginTop", "12px"),
                ),
            },
        ],
        ..Default::default()
    }
}

fn title(icon: &str, color: &str, value: impl Into<String>) -> Vec<DialogContent> {
    vec![DialogContent::Group {
        items: vec![
            DialogContent::Icon {
                name: icon.to_string(),
                styles: Some(
                    CssStyles::new()
                        .add("color", &format!("var(--color-{color})"))
                        .add("height", "1.2rem"),
                ),
            },
            text(value),
        ],
        styles: Some(CssStyles::new().add("alignItems", "center")),
    }]
}

fn text(value: impl Into<String>) -> DialogContent {
    DialogContent::Text {
        value: value.into(),
        styles: None,
    }
}
