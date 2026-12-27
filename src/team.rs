#![doc = include_str!("../docs/team.md")]
pub mod coach;
pub mod defense;
pub mod offense;

#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars;
#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
#[cfg(feature = "wasm")]
use tsify_next::Tsify;

use crate::game::play::PlaySimulatable;
use crate::game::score::ScoreSimulatable;
use crate::team::coach::FootballTeamCoach;
use crate::team::defense::FootballTeamDefense;
use crate::team::offense::FootballTeamOffense;

pub const DEFAULT_TEAM_NAME: &str = "Null Island Defaults";
pub const DEFAULT_TEAM_SHORT_NAME: &str = "NULL";

/// # `FootballTeamRaw` struct
///
/// A `FootballTeamRaw` is a `FootballTeam` before its properties have been
/// validated
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub struct FootballTeamRaw {
    name: String,
    short_name: String,
    coach: FootballTeamCoach,
    defense: FootballTeamDefense,
    offense: FootballTeamOffense,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>
}

/// Whether a color is a hex color of the form `#rrggbb`
fn is_hex_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl FootballTeamRaw {
    pub fn validate(&self) -> Result<(), String> {
        // Ensure the team color, if given, is a hex color
        if let Some(color) = &self.color {
            if !is_hex_color(color) {
                return Err(
                    format!(
                        "Team color is not a hex color of the form #rrggbb: {}",
                        color
                    )
                )
            }
        }

        // Ensure the team name is no longer than 64 characters
        if self.name.len() > 64 {
            return Err(
                format!(
                    "Team name is longer than 64 characters: {}",
                    self.name
                )
            )
        }

        // Ensure the team acronym is no longer than 4 characters
        if self.short_name.len() > 4 {
            return Err(
                format!(
                    "Team short name is longer than 4 characters: {}",
                    self.short_name
                )
            )
        }
        Ok(())
    }
}

/// # `FootballTeam` struct
///
/// A `FootballTeam` represents a football team
///
/// A team may also carry a logo and a color for displaying it. Both are
/// optional, are left out of its JSON when absent, and are ignored by the
/// simulation.
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi, type_suffix = "Data"))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Default, Serialize)]
pub struct FootballTeam {
    name: String,
    short_name: String,
    coach: FootballTeamCoach,
    defense: FootballTeamDefense,
    offense: FootballTeamOffense,
    /// The team's logo, as a URL (a data URL included)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    /// The team's color, as a hex color of the form `#rrggbb`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>
}

impl TryFrom<FootballTeamRaw> for FootballTeam {
    type Error = String;

    fn try_from(item: FootballTeamRaw) -> Result<Self, Self::Error> {
        // Validate the raw team
        match item.validate() {
            Ok(()) => (),
            Err(error) => return Err(error),
        };

        // If valid, then convert
        Ok(
            FootballTeam{
                name: item.name,
                short_name: item.short_name,
                coach: item.coach,
                offense: item.offense,
                defense: item.defense,
                logo: item.logo,
                color: item.color
            }
        )
    }
}

impl<'de> Deserialize<'de> for FootballTeam {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // Only deserialize if the conversion from raw succeeds
        let raw = FootballTeamRaw::deserialize(deserializer)?;
        FootballTeam::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PlaySimulatable for FootballTeam {
    /// Borrow the team's coach
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::game::play::PlaySimulatable;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let my_coach = my_team.coach();
    /// ```
    fn coach(&self) -> &FootballTeamCoach {
        &self.coach
    }

    /// Borrow the team's offense
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::game::play::PlaySimulatable;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let my_offense = my_team.offense();
    /// ```
    fn offense(&self) -> &FootballTeamOffense {
        &self.offense
    }

    /// Borrow the team's defense
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::game::play::PlaySimulatable;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let my_defense = my_team.defense();
    /// ```
    fn defense(&self) -> &FootballTeamDefense {
        &self.defense
    }
}

impl ScoreSimulatable for FootballTeam {
    /// Get the football team's name
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let name = my_team.name();
    /// ```
    fn name(&self) -> &str {
        &self.name
    }

    /// Get the overall of the defense
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::game::score::ScoreSimulatable;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::from_overalls("My Team", "TEAM", 25, 75).unwrap();
    /// let defense_overall = my_team.defense_overall();
    /// assert!(defense_overall == 75);
    /// ```
    fn defense_overall(&self) -> u32 {
        self.defense.overall()
    }

    /// Get the overall of the offense
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::game::score::ScoreSimulatable;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::from_overalls("My Team", "TEAM", 25, 75).unwrap();
    /// let offense_overall = my_team.offense_overall();
    /// assert!(offense_overall == 25);
    /// ```
    fn offense_overall(&self) -> u32 {
        self.offense.overall()
    }
}

impl FootballTeam {
    /// Constructor for the `FootballTeam` struct in which each
    /// overall is defaulted to 50_i32, and the name is defaulted
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// ```
    pub fn new() -> FootballTeam {
        FootballTeam{
            name: String::from(DEFAULT_TEAM_NAME),
            short_name: String::from(DEFAULT_TEAM_SHORT_NAME),
            coach: FootballTeamCoach::new(),
            offense: FootballTeamOffense::new(),
            defense: FootballTeamDefense::new(),
            logo: None,
            color: None
        }
    }

    /// Constructor for the `FootballTeam` struct in which an offense and defense
    /// are constructed given their overalls
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::from_overalls("My Team", "TEAM", 25, 75);
    /// ```
    pub fn from_overalls(name: &str, short_name: &str, offense_overall: u32, defense_overall: u32) -> Result<FootballTeam, String> {
        let offense = FootballTeamOffense::from_overall(offense_overall)?;
        let defense = FootballTeamDefense::from_overall(defense_overall)?;
        Ok(
            FootballTeam{
                name: String::from(name),
                short_name: String::from(short_name),
                coach: FootballTeamCoach::new(),
                offense,
                defense,
                logo: None,
                color: None
            }
        )
    }

    /// Constructor for the `FootballTeam` struct in which each
    /// property is given as an argument.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::team::coach::FootballTeamCoach;
    /// use fbsim_core::team::offense::FootballTeamOffense;
    /// use fbsim_core::team::defense::FootballTeamDefense;
    ///
    /// let my_coach = FootballTeamCoach::new();
    /// let my_defense = FootballTeamDefense::new();
    /// let my_offense = FootballTeamOffense::new();
    /// let my_team = FootballTeam::from_properties("My Team", "TEAM", my_coach, my_offense, my_defense);
    /// ```
    pub fn from_properties(name: &str, short_name: &str, coach: FootballTeamCoach, offense: FootballTeamOffense, defense: FootballTeamDefense) -> FootballTeam {
        FootballTeam{
            name: String::from(name),
            short_name: String::from(short_name),
            coach,
            offense,
            defense,
            logo: None,
            color: None
        }
    }

    /// Get the football team's name
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let name = my_team.name();
    /// ```
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the football team's name mutably
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let mut my_team = FootballTeam::new();
    /// let mut name = my_team.name_mut();
    /// ```
    pub fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    /// Borrow the football team's short name / acronym
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// let short_name = my_team.short_name();
    /// ```
    pub fn short_name(&self) -> &str {
        &self.short_name
    }

    /// Borrow the football team's short name / acronym mutably
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let mut my_team = FootballTeam::new();
    /// let mut short_name = my_team.short_name_mut();
    /// ```
    pub fn short_name_mut(&mut self) -> &mut String {
        &mut self.short_name
    }

    /// Borrow the football team's logo, a URL, if it has one
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// assert!(my_team.logo().is_none());
    /// ```
    pub fn logo(&self) -> Option<&str> {
        self.logo.as_deref()
    }

    /// Set or clear the football team's logo, a URL
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let mut my_team = FootballTeam::new();
    /// my_team.set_logo(Some("https://example.com/logo.png"));
    /// assert_eq!(my_team.logo(), Some("https://example.com/logo.png"));
    /// ```
    pub fn set_logo(&mut self, logo: Option<&str>) {
        self.logo = logo.map(String::from);
    }

    /// Borrow the football team's color, a hex color of the form `#rrggbb`,
    /// if it has one
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let my_team = FootballTeam::new();
    /// assert!(my_team.color().is_none());
    /// ```
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Set or clear the football team's color, a hex color of the form
    /// `#rrggbb`
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    ///
    /// let mut my_team = FootballTeam::new();
    /// assert!(my_team.set_color(Some("#1a5276")).is_ok());
    /// assert!(my_team.set_color(Some("blue")).is_err());
    /// assert_eq!(my_team.color(), Some("#1a5276"));
    /// ```
    pub fn set_color(&mut self, color: Option<&str>) -> Result<(), String> {
        if let Some(c) = color {
            if !is_hex_color(c) {
                return Err(format!("Team color is not a hex color of the form #rrggbb: {}", c));
            }
        }
        self.color = color.map(String::from);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_football_team_from_properties() {
        // Test offense overall OOB high
        let result_a = FootballTeam::from_overalls("Test Team", "TEST", 200, 50);
        let expected_a: Result<FootballTeam, String> = Err(
            String::from("Passing attribute is out of range [0, 100]: 200")
        );
        assert_eq!(
            result_a,
            expected_a
        );

        // Test defense overall OOB high
        let result_b = FootballTeam::from_overalls("Test Team", "TEST", 50, 150);
        let expected_b: Result<FootballTeam, String> = Err(
            String::from("Blitzing attribute is out of range [0, 100]: 150")
        );
        assert_eq!(
            result_b,
            expected_b
        );
    }

    #[test]
    fn test_logo_and_color_round_trip() {
        let mut team = FootballTeam::from_overalls("Test Team", "TEST", 50, 50).unwrap();
        team.set_logo(Some("data:image/png;base64,AAAA"));
        team.set_color(Some("#1A5276")).unwrap();

        let json = serde_json::to_value(&team).unwrap();
        assert_eq!(json["logo"], "data:image/png;base64,AAAA");
        assert_eq!(json["color"], "#1A5276");

        let read: FootballTeam = serde_json::from_value(json).unwrap();
        assert_eq!(read, team);
    }

    #[test]
    fn test_logo_and_color_absent() {
        // Absent values are left out of the JSON
        let team = FootballTeam::from_overalls("Test Team", "TEST", 50, 50).unwrap();
        let mut json = serde_json::to_value(&team).unwrap();
        let object = json.as_object().unwrap();
        assert!(!object.contains_key("logo"));
        assert!(!object.contains_key("color"));

        // A team written before the fields existed still reads
        let read: FootballTeam = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(read, team);

        // An explicit null reads as absent
        json["logo"] = serde_json::Value::Null;
        json["color"] = serde_json::Value::Null;
        let read: FootballTeam = serde_json::from_value(json).unwrap();
        assert!(read.logo().is_none());
        assert!(read.color().is_none());
    }

    #[test]
    fn test_color_validation() {
        let team = FootballTeam::from_overalls("Test Team", "TEST", 50, 50).unwrap();
        for bad in ["blue", "#12345", "#1234567", "1a5276#", "#gggggg", "#1a527é"] {
            let mut json = serde_json::to_value(&team).unwrap();
            json["color"] = serde_json::json!(bad);
            let read: Result<FootballTeam, _> = serde_json::from_value(json);
            assert!(read.is_err(), "accepted color {}", bad);
        }

        let mut team = team;
        assert!(team.set_color(Some("blue")).is_err());
        assert!(team.color().is_none());
        assert!(team.set_color(Some("#922b21")).is_ok());
        assert!(team.set_color(None).is_ok());
        assert!(team.color().is_none());
    }
}
