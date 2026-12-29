//! A saved icon's recipe, kept as `recipe.json` beside the source it was built from.

use serde::{Deserialize, Serialize};

use super::built_in::BuiltInIconStyle;
use super::style::IconStyle;
use crate::storage::Timestamp;

/// A saved icon's look, where its glyph came from, and when it was made and last used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct IconRecipe {
    pub name: String,
    /// The source's file name in the saved icon's folder: source.svg, source.ico, source.png…
    pub source_file_name: String,
    /// For a built-in icon, which one, so the builder can say so. Its SVG is the source file all the same.
    pub built_in_icon_id: Option<String>,
    pub built_in_icon_style: Option<BuiltInIconStyle>,
    pub style: IconStyle,
    #[serde(default)]
    pub created: Timestamp,
    #[serde(default)]
    pub last_used: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::IconShape;

    #[test]
    fn recipe_round_trips_with_the_winui_apps_names() {
        let recipe = IconRecipe {
            name: "Photo".into(),
            source_file_name: "source.svg".into(),
            built_in_icon_id: Some("music_note_2".into()),
            built_in_icon_style: Some(BuiltInIconStyle::Filled),
            style: IconStyle {
                icon_color: Some("#00FF00".into()),
                shape: IconShape::Circle,
                fill_shape: true,
                fill_zoom: 1.5,
                outline_thickness: 0.05,
                fill_offset_x: 0.25,
                fill_offset_y: -0.1,
                folder_color: Some("#3B8EE0".into()),
                folder_offset_x: 0.2,
                ..IconStyle::default()
            },
            created: Timestamp::now(),
            last_used: Timestamp::now(),
        };

        let json = serde_json::to_value(&recipe).unwrap();

        assert_eq!(json["BuiltInIconStyle"], "Filled");
        assert_eq!(json["Style"]["Shape"], "Circle");
        assert_eq!(json["Style"]["FillOffsetY"], -0.1);
        assert_eq!(serde_json::from_value::<IconRecipe>(json).unwrap(), recipe);
    }

    #[test]
    fn recipe_saved_before_fill_and_outline_loads_with_them_off() {
        let json = r##"{
            "Name": "Music",
            "SourceFileName": "source.svg",
            "Style": { "IconColor": null, "Shape": "Rounded", "BackgroundColor": "#FF0000", "IconScale": 0.6 },
            "Created": "2026-10-18T09:00:00+02:00",
            "LastUsed": "2026-10-18T10:00:00+02:00"
        }"##;

        let recipe: IconRecipe = serde_json::from_str(json).unwrap();

        let expected = IconStyle {
            shape: IconShape::Rounded,
            background_color: "#FF0000".into(),
            icon_scale: 0.6,
            ..IconStyle::default()
        };
        assert_eq!(recipe.style, expected);
        assert!(!expected.fill_shape && expected.outline_thickness == 0.0);
        assert_eq!(recipe.built_in_icon_id, None);
    }
}
