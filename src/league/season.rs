#![doc = include_str!("../../docs/league/season.md")]
pub mod conference;
pub mod matchup;
pub mod playoffs;
pub mod week;

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::team::FootballTeam;
use crate::league::matchup::LeagueTeamRecord;
use crate::league::season::conference::{
    LeagueConference, LeagueDivision, MAX_CONFERENCE_NAME_LEN, MAX_DIVISION_NAME_LEN,
};
use crate::league::season::week::LeagueSeasonWeek;
use crate::league::season::matchup::{LeagueSeasonMatchup, LeagueSeasonMatchups};
use crate::league::season::playoffs::{LeagueSeasonPlayoffs, PlayoffTeamStatus};
use crate::league::season::playoffs::picture::PlayoffPicture;
use crate::game::matchup::FootballMatchupResult;
use crate::game::play::{Game, GameSimulator};

#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars;
#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars::JsonSchema;
use chrono::Datelike;
use rand::{Rng, SeedableRng};
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use serde::{Serialize, Deserialize, Deserializer};

/// # `LeagueSeasonRaw` struct
///
/// A `LeagueSeasonRaw` represents a freshly deserialized `LeagueSeason` prior
/// to any validation of the type having been completed.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub struct LeagueSeasonRaw {
    pub year: usize,
    pub teams: BTreeMap<usize, FootballTeam>,
    #[serde(default)]
    pub conferences: Vec<LeagueConference>,
    pub weeks: Vec<LeagueSeasonWeek>,
    pub playoffs: LeagueSeasonPlayoffs,
    #[serde(default)]
    pub schedule_options: Option<LeagueSeasonScheduleOptions>,
    #[serde(default)]
    pub playoff_options: Option<LeagueSeasonPlayoffOptions>,
}

impl Default for LeagueSeasonRaw {
    /// Default constructor for the `LeagueSeasonRaw` struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::default();
    /// ```
    fn default() -> Self {
        LeagueSeasonRaw{
            year: chrono::Utc::now().year() as usize,
            teams: BTreeMap::new(),
            conferences: Vec::new(),
            weeks: Vec::new(),
            playoffs: LeagueSeasonPlayoffs::new(),
            schedule_options: None,
            playoff_options: None,
        }
    }
}

impl LeagueSeasonRaw {
    /// Constructor for the `LeagueSeasonRaw` struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// ```
    pub fn new() -> LeagueSeasonRaw {
        LeagueSeasonRaw::default()
    }

    /// Determine based on the matchups whether the season has started
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let started = raw_league_season.started();
    /// ```
    pub fn started(&self) -> bool {
        // If no season weeks, then the season hasn't started
        if self.weeks.is_empty() {
            return false;
        }

        // Loop through the season weeks and check if any are started
        for week in self.weeks.iter() {
            if week.started() {
                return true;
            }
        }
        false
    }

    /// Determine whether the regular season is complete
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let complete = raw_league_season.regular_season_complete();
    /// ```
    pub fn regular_season_complete(&self) -> bool {
        // If no season weeks, then the season isn't complete
        if self.weeks.is_empty() {
            return false;
        }

        // Loop through the season weeks and check if any are not complete
        for week in self.weeks.iter() {
            if !week.complete() {
                return false;
            }
        }
        true
    }

    /// Determine whether the season is complete
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let complete = raw_league_season.complete();
    /// ```
    pub fn complete(&self) -> bool {
        if !self.regular_season_complete() {
            false
        } else {
            self.playoffs.complete()
        }
    }

    /// Validates a LeagueSeasonRaw before deserializing it
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let valid_res = raw_league_season.validate();
    /// ```
    pub fn validate(&self) -> Result<(), String> {
        // If a schedule has been generated
        let num_weeks = self.weeks.len();
        if num_weeks > 0 {
            let num_teams = self.teams.len();
            
            // Check whether the number of games is between the prescribed min and max
            let max_num_weeks = (num_teams - 1) * 3;
            if num_weeks > max_num_weeks {
                return Err(
                    format!(
                        "Schedule can involve teams playing each other team at most 3 times ({} games): {} given",
                        max_num_weeks, num_weeks
                    )
                )
            }
            if num_weeks < num_teams {
                return Err(
                    format!(
                        "Schedule must involve teams playing each other team at least 1 time ({} games): {} given",
                        num_teams, num_weeks
                    )
                )
            }
        }

        // Ensure if the season is started or complete that there are an even
        // number of teams greater than 4
        if self.started() {
            let num_teams = self.teams.len();
            if num_teams < 4 {
                return Err(
                    format!(
                        "Season {} has started, but has fewer than 4 team(s): {}",
                        self.year,
                        num_teams
                    )
                );
            }
            if !num_teams.is_multiple_of(2) {
                return Err(
                    format!(
                        "Season {} has started, but has an odd number of teams: {}",
                        self.year,
                        num_teams
                    )
                );
            }
        }

        // Validate conference team IDs
        let mut seen_conference_teams = HashSet::new();
        for (conf_index, conference) in self.conferences.iter().enumerate() {
            for &team_id in &conference.all_teams() {
                // Ensure the team ID exists in the season
                if !self.teams.contains_key(&team_id) {
                    return Err(format!(
                        "Conference {} ('{}') references nonexistent team ID: {}",
                        conf_index, conference.name(), team_id
                    ));
                }
                // Ensure no duplicate team IDs across conferences
                if !seen_conference_teams.insert(team_id) {
                    return Err(format!(
                        "Duplicate team ID {} found across conferences (detected in conference {} '{}')",
                        team_id, conf_index, conference.name()
                    ));
                }
            }
        }

        // Validate the season weeks
        let mut prev_started: bool = false;
        let mut prev_completed: bool = false;
        for (i, week) in self.weeks.iter().enumerate() {
            let mut found_ids: Vec<usize> = Vec::new();

            // Ensure later weeks are not simulated before earlier weeks
            let week_started = week.started();
            let week_complete = week.complete();
            if i > 0 && !prev_started && week_started {
                return Err(
                    format!(
                        "Season {} week {} is started but a previous week is not",
                        self.year, i
                    )
                );
            }
            if i > 0 && !prev_completed && week_complete {
                return Err(
                    format!(
                        "Season {} week {} is complete but a previous week is not",
                        self.year, i
                    )
                );
            }
            prev_started = week_started;
            prev_completed = week_complete;

            for (j, matchup) in week.matchups().iter().enumerate() {
                let home_id = matchup.home_team();
                let away_id = matchup.away_team();

                // Ensure all matchups map to valid season team IDs
                if !self.teams.contains_key(home_id) {
                    return Err(
                        format!(
                            "Season {} week {} matchup {} contains nonexistent home team ID: {}",
                            self.year,
                            i, j,
                            home_id
                        )
                    );
                }
                if !self.teams.contains_key(away_id) {
                    return Err(
                        format!(
                            "Season {} week {} matchup {} contains nonexistent away team ID: {}",
                            self.year,
                            i, j,
                            away_id
                        )
                    )
                }

                // Ensure each team plays at most once per week
                if found_ids.contains(home_id) {
                    return Err(
                        format!(
                            "Team {} plays multiple times in season {} week {}, detected in matchup {}",
                            home_id,
                            self.year,
                            i, j
                        )
                    )
                }
                if found_ids.contains(away_id) {
                    return Err(
                        format!(
                            "Team {} plays multiple times in season {} week {}, detected in matchup {}",
                            away_id,
                            self.year,
                            i, j
                        )
                    )
                }
                found_ids.push(*home_id);
                found_ids.push(*away_id);
            }
        }
        Ok(())
    }
}

/// # `LeagueSeasonScheduleOptions` struct
///
/// A `LeagueSeasonScheduleOptions` represents a collection of options used
/// to generate a season schedule
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub struct LeagueSeasonScheduleOptions {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub weeks: Option<usize>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub shift: Option<usize>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub permute: Option<bool>,
    /// Number of games per division opponent (default: 2)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub division_games: Option<usize>,
    /// Number of games per non-division conference opponent (default: 1)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub conference_games: Option<usize>,
    /// Total number of cross-conference games per team (default: 0)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub cross_conference_games: Option<usize>,
}

impl Default for LeagueSeasonScheduleOptions {
    /// Default constructor for the `LeagueSeasonScheduleOptions` struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// let my_schedule_options = LeagueSeasonScheduleOptions::new();
    /// ```
    fn default() -> Self {
        LeagueSeasonScheduleOptions{
            weeks: None,
            shift: None,
            permute: None,
            division_games: None,
            conference_games: None,
            cross_conference_games: None,
        }
    }
}

impl LeagueSeasonScheduleOptions {
    /// Constructor for the `LeagueSeasonScheduleOptions` struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// let my_schedule_options = LeagueSeasonScheduleOptions::new();
    /// ```
    pub fn new() -> LeagueSeasonScheduleOptions {
        LeagueSeasonScheduleOptions::default()
    }
}

/// # `LeagueSeasonPlayoffOptions` struct
///
/// Options for generating playoffs. Supports both single-bracket and
/// multi-conference bracket modes.
///
/// Any option left out when deserializing takes its default (see
/// `LeagueSeasonPlayoffOptions::default`), so `{ "num_playoff_teams": 4 }` is
/// a complete set of options.
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LeagueSeasonPlayoffOptions {
    /// Total number of playoff teams (used when not using conference brackets;
    /// default: 2)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub num_playoff_teams: usize,
    /// If true and the league has multiple conferences, use separate conference
    /// brackets plus a winners bracket for conference champions (default: false)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub use_conference_brackets: bool,
    /// Number of playoff teams per conference (only used when
    /// `use_conference_brackets` is true and the league has multiple conferences;
    /// default: 2)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub playoff_teams_per_conference: usize,
    /// If true, division winners are guaranteed playoff spots regardless of
    /// record (only used when `use_conference_brackets` is true; default: false)
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub division_winners_guaranteed: bool,
}

impl Default for LeagueSeasonPlayoffOptions {
    fn default() -> Self {
        LeagueSeasonPlayoffOptions {
            num_playoff_teams: 2,
            use_conference_brackets: false,
            playoff_teams_per_conference: 2,
            division_winners_guaranteed: false,
        }
    }
}

impl LeagueSeasonPlayoffOptions {
    /// Constructor for the `LeagueSeasonPlayoffOptions` struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// let my_playoff_options = LeagueSeasonPlayoffOptions::new();
    /// ```
    pub fn new() -> LeagueSeasonPlayoffOptions {
        LeagueSeasonPlayoffOptions::default()
    }
}

/// # `LeagueTeamSeasonResult` struct
///
/// Includes a team's regular season record and playoff record and status
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi))]
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct LeagueTeamSeasonResult {
    year: usize,
    record: LeagueTeamRecord,
    playoff_record: LeagueTeamRecord,
    playoffs_generated: bool,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    playoff_status: Option<PlayoffTeamStatus>,
}

impl LeagueTeamSeasonResult {
    /// The year of the season
    pub fn year(&self) -> usize {
        self.year
    }

    /// The team's regular-season record
    pub fn record(&self) -> &LeagueTeamRecord {
        &self.record
    }

    /// The team's playoff record
    pub fn playoff_record(&self) -> &LeagueTeamRecord {
        &self.playoff_record
    }

    /// Whether the season's playoffs have been generated
    pub fn playoffs_generated(&self) -> bool {
        self.playoffs_generated
    }

    /// Where the team stands in the playoffs; `None` if it is not in them
    /// (it missed them if they are generated)
    pub fn playoff_status(&self) -> Option<&PlayoffTeamStatus> {
        self.playoff_status.as_ref()
    }
}

/// # `LeagueSeason` struct
///
/// A `LeagueSeason` represents a season of a football league.
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, type_suffix = "Data"))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize)]
pub struct LeagueSeason {
    year: usize,
    teams: BTreeMap<usize, FootballTeam>,
    conferences: Vec<LeagueConference>,
    #[cfg_attr(feature = "wasm", tsify(type = "LeagueSeasonWeek[]"))]
    weeks: Vec<LeagueSeasonWeek>,
    #[cfg_attr(feature = "wasm", tsify(type = "LeagueSeasonPlayoffs"))]
    playoffs: LeagueSeasonPlayoffs,
    #[cfg_attr(feature = "wasm", tsify(optional, type = "LeagueSeasonScheduleOptions"))]
    schedule_options: Option<LeagueSeasonScheduleOptions>,
    #[cfg_attr(feature = "wasm", tsify(optional, type = "LeagueSeasonPlayoffOptions"))]
    playoff_options: Option<LeagueSeasonPlayoffOptions>
}

impl TryFrom<LeagueSeasonRaw> for LeagueSeason {
    type Error = String;

    fn try_from(item: LeagueSeasonRaw) -> Result<Self, Self::Error> {
        // Validate the raw season
        match item.validate() {
            Ok(()) => (),
            Err(error) => return Err(error),
        };

        // If valid, then convert
        Ok(
            LeagueSeason{
                year: item.year,
                teams: item.teams,
                conferences: item.conferences,
                weeks: item.weeks,
                playoffs: item.playoffs,
                schedule_options: item.schedule_options,
                playoff_options: item.playoff_options,
            }
        )
    }
}

impl<'de> Deserialize<'de> for LeagueSeason {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // Only deserialize if the conversion from raw succeeds
        let raw = LeagueSeasonRaw::deserialize(deserializer)?;
        LeagueSeason::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl Default for LeagueSeason {
    /// Default constructor for the `LeagueSeason` struct, with the year
    /// defaulting to the current year
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::default();
    /// ```
    fn default() -> Self {
        LeagueSeason{
            year: chrono::Utc::now().year() as usize,
            teams: BTreeMap::new(),
            conferences: Vec::new(),
            weeks: Vec::new(),
            playoffs: LeagueSeasonPlayoffs::new(),
            schedule_options: None,
            playoff_options: None,
        }
    }
}

impl LeagueSeason {
    /// Constructor for the `LeagueSeason` struct, with the year
    /// defaulting to the current year
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// ```
    pub fn new() -> LeagueSeason {
        LeagueSeason::default()
    }

    /// Borrow the year the season took place
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// let my_season_year = my_league_season.year();
    /// ```
    pub fn year(&self) -> &usize {
        &self.year
    }

    /// Mutably borrow the year the season took place
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut my_season_year = my_league_season.year_mut();
    /// ```
    pub fn year_mut(&mut self) -> &mut usize {
        &mut self.year
    }

    /// The options the season's schedule was generated with, as given to
    /// `generate_schedule`; `None` before it is generated
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new()).unwrap();
    /// }
    /// assert!(my_league_season.schedule_options().is_none());
    ///
    /// let mut options = LeagueSeasonScheduleOptions::new();
    /// options.weeks = Some(3);
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(options.clone(), &mut rng).unwrap();
    /// assert_eq!(my_league_season.schedule_options(), Some(&options));
    /// ```
    pub fn schedule_options(&self) -> Option<&LeagueSeasonScheduleOptions> {
        self.schedule_options.as_ref()
    }

    /// Get the season's playoff options
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// assert!(my_league_season.playoff_options().is_none());
    /// ```
    pub fn playoff_options(&self) -> Option<&LeagueSeasonPlayoffOptions> {
        self.playoff_options.as_ref()
    }

    /// Set the season's playoff options before the first playoff game has been
    /// played
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new()).unwrap();
    /// }
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(options.clone()).unwrap();
    /// assert_eq!(my_league_season.playoff_options(), Some(&options));
    /// ```
    pub fn set_playoff_options(&mut self, options: LeagueSeasonPlayoffOptions) -> Result<(), String> {
        if self.playoffs.started() {
            return Err(format!(
                "Cannot set the playoff options for season {}: playoffs already started",
                self.year
            ));
        }
        self.check_playoff_options(&options)?;
        if self.playoff_options.as_ref() != Some(&options) {
            self.playoffs = LeagueSeasonPlayoffs::new();
        }
        self.playoff_options = Some(options);
        Ok(())
    }

    /// The team that won the season's championship, once it is played
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// assert!(my_league_season.champion().is_none());
    /// ```
    pub fn champion(&self) -> Option<usize> {
        self.playoffs.champion()
    }

    /// A new pre-season for the given year with this season's teams (as
    /// they were in it), conferences and divisions, and playoff options
    pub fn copy_for_year(&self, year: usize) -> LeagueSeason {
        LeagueSeason {
            year,
            teams: self.teams.clone(),
            conferences: self.conferences.clone(),
            playoff_options: self.playoff_options.clone(),
            ..LeagueSeason::default()
        }
    }

    /// Borrow the teams which competed in the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// let my_season_teams = my_league_season.teams();
    /// ```
    pub fn teams(&self) -> &BTreeMap<usize, FootballTeam> {
        &self.teams
    }

    /// Mutably borrow the year the season took place
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut my_season_teams = my_league_season.teams_mut();
    /// ```
    pub fn teams_mut(&mut self) -> &mut BTreeMap<usize, FootballTeam> {
        &mut self.teams
    }

    /// Add a team to the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// let my_season_team = FootballTeam::new();
    /// my_league_season.add_team(0, my_season_team);
    /// ```
    pub fn add_team(&mut self, id: usize, team: FootballTeam) -> Result<(), String> {
        // Ensure the season has not already started
        if self.started() {
            return Err("Season has already started, cannot add new team".to_string());
        }

        // Ensure the given ID is unique
        if self.teams.contains_key(&id) {
            return Err(format!("Team with ID {} already exists", id));
        }

        // Add the team
        self.teams.insert(id, team);
        Ok(())
    }

    /// Check if a team exists in the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Team 0 should not exist at this point
    /// assert!(!my_league_season.team_exists(0));
    ///
    /// // Add team 0 to the season
    /// let my_season_team = FootballTeam::new();
    /// my_league_season.add_team(0, my_season_team);
    ///
    /// // Team 0 should now exist
    /// assert!(my_league_season.team_exists(0));
    /// ```
    pub fn team_exists(&self, id: usize) -> bool {
        self.teams.contains_key(&id)
    }

    /// Borrows an immutable `FootballTeam` from a `LeagueSeason` given
    /// the team ID
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Instantiate a new LeagueSeason
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Instantiate a new FootballTeam
    /// let my_season_team = FootballTeam::new();
    ///
    /// // Add the team with ID 2
    /// let my_season_teams = my_league_season.teams_mut();
    /// my_season_teams.insert(2, my_season_team);
    ///
    /// // Get the LeagueTeam with ID 2
    /// let my_season_team = my_league_season.team(2);
    /// ```
    pub fn team(&self, id: usize) -> Option<&FootballTeam> {
        self.teams.get(&id)
    }

    /// Borrows a mutable `FootballTeam` from a `LeagueSeason` given the
    /// team ID
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Instantiate a new LeagueSeason
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Instantiate a new FootballTeam
    /// let mut my_season_team = FootballTeam::new();
    ///
    /// // Add the team with ID 2
    /// let my_season_teams = my_league_season.teams_mut();
    /// my_season_teams.insert(2, my_season_team);
    ///
    /// // Get the LeagueTeam with ID 2
    /// let mut my_season_team = my_league_season.team_mut(2);
    /// ```
    pub fn team_mut(&mut self, id: usize) -> Option<&mut FootballTeam> {
        self.teams.get_mut(&id)
    }

    /// Borrow the conferences in the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let season = LeagueSeason::new();
    /// let conferences = season.conferences();
    /// ```
    pub fn conferences(&self) -> &Vec<LeagueConference> {
        &self.conferences
    }

    /// Mutably borrow the conferences in the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut season = LeagueSeason::new();
    /// let conferences = season.conferences_mut();
    /// ```
    pub fn conferences_mut(&mut self) -> &mut Vec<LeagueConference> {
        &mut self.conferences
    }

    /// Add a conference to the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::LeagueConference;
    ///
    /// let mut season = LeagueSeason::new();
    /// let conference = LeagueConference::with_name("AFC");
    /// season.add_conference(conference);
    /// ```
    pub fn add_conference(&mut self, conference: LeagueConference) -> Result<(), String> {
        self.check_conference_name(conference.name(), None)?;
        let existing_teams: Vec<usize> = self
            .conferences
            .iter()
            .flat_map(|c| c.all_teams())
            .collect();
        for team_id in conference.all_teams() {
            if existing_teams.contains(&team_id) {
                return Err(format!(
                    "Team with ID {} already exists in another conference",
                    team_id
                ));
            }
        }
        self.conferences.push(conference);
        Ok(())
    }

    /// A conference of the season, by index, to edit
    fn conference_at_mut(&mut self, conference: usize) -> Result<&mut LeagueConference, String> {
        self.conferences
            .get_mut(conference)
            .ok_or_else(|| format!("No conference with index {}", conference))
    }

    /// The refusal of a non-empty conference name another conference of the
    /// season already has (`except` is the conference being renamed)
    fn check_conference_name(&self, name: &str, except: Option<usize>) -> Result<(), String> {
        if name.len() > MAX_CONFERENCE_NAME_LEN {
            return Err(format!(
                "Conference name '{}' exceeds maximum length of {} characters",
                name, MAX_CONFERENCE_NAME_LEN
            ));
        }
        let in_use = self
            .conferences
            .iter()
            .enumerate()
            .any(|(i, c)| Some(i) != except && c.name() == name);
        if !name.is_empty() && in_use {
            return Err(format!("Conference name '{}' is already in use", name));
        }
        Ok(())
    }

    /// Rename a conference of the season, by index
    ///
    /// Refused once the schedule is generated, for a name over 64 characters,
    /// and for a name another conference of the season already has (several
    /// conferences may be unnamed).
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // A season with one conference of one division
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut conference = LeagueConference::with_name("North");
    /// conference.add_division(LeagueDivision::with_name("East")).unwrap();
    /// my_league_season.add_conference(conference).unwrap();
    ///
    /// my_league_season.rename_conference(0, "South").unwrap();
    /// assert_eq!(my_league_season.conferences()[0].name(), "South");
    /// ```
    pub fn rename_conference(&mut self, conference: usize, name: &str) -> Result<(), String> {
        if !self.weeks.is_empty(){
            return Err(format!(
                "Cannot rename conference {}: Schedule already generated",
                conference
            ))
        }
        self.check_conference_name(name, Some(conference))?;
        *self.conference_at_mut(conference)?.name_mut() = name.to_string();
        Ok(())
    }

    /// Add an empty division to a conference of the season, returning its
    /// index in the conference
    ///
    /// Refused once the schedule is generated, and for a name over 64
    /// characters.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // A season with one conference of one division
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut conference = LeagueConference::with_name("North");
    /// conference.add_division(LeagueDivision::with_name("East")).unwrap();
    /// my_league_season.add_conference(conference).unwrap();
    ///
    /// assert_eq!(my_league_season.add_division(0, "West"), Ok(1));
    /// assert_eq!(my_league_season.conferences()[0].divisions()[1].name(), "West");
    /// ```
    pub fn add_division(&mut self, conference: usize, name: &str) -> Result<usize, String> {
        if !self.weeks.is_empty(){
            return Err(format!(
                "Cannot add division to conference {}: Schedule already generated",
                conference
            ));
        }
        if name.len() > MAX_DIVISION_NAME_LEN {
            return Err(format!(
                "Division name '{}' exceeds maximum length of {} characters",
                name, MAX_DIVISION_NAME_LEN
            ));
        }
        let conference = self.conference_at_mut(conference)?;
        conference.add_division(LeagueDivision::with_name(name))?;
        Ok(conference.divisions().len() - 1)
    }

    /// Rename a division of a conference of the season, by index
    ///
    /// Refused once the schedule is generated, and for a name over 64
    /// characters.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // A season with one conference of one division
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut conference = LeagueConference::with_name("North");
    /// conference.add_division(LeagueDivision::with_name("East")).unwrap();
    /// my_league_season.add_conference(conference).unwrap();
    ///
    /// my_league_season.rename_division(0, 0, "Central").unwrap();
    /// assert_eq!(my_league_season.conferences()[0].divisions()[0].name(), "Central");
    /// ```
    pub fn rename_division(&mut self, conference: usize, division: usize, name: &str) -> Result<(), String> {
        if !self.weeks.is_empty(){
            return Err(format!(
                "Cannot rename division {} in conference {}: Schedule already generated",
                division, conference
            ));
        }
        if name.len() > MAX_DIVISION_NAME_LEN {
            return Err(format!(
                "Division name '{}' exceeds maximum length of {} characters",
                name, MAX_DIVISION_NAME_LEN
            ));
        }
        let target = self
            .conference_at_mut(conference)?
            .division_mut(division)
            .ok_or_else(|| format!("No division with index {} in conference {}", division, conference))?;
        *target.name_mut() = name.to_string();
        Ok(())
    }

    /// Remove an empty division from a conference of the season, by index;
    /// the divisions after it move up one index
    ///
    /// Refused once the schedule is generated, and for a division that still
    /// has teams (they would be left in no division).
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // A season with one conference of one division
    /// let mut my_league_season = LeagueSeason::new();
    /// let mut conference = LeagueConference::with_name("North");
    /// conference.add_division(LeagueDivision::with_name("East")).unwrap();
    /// my_league_season.add_conference(conference).unwrap();
    ///
    /// my_league_season.remove_division(0, 0).unwrap();
    /// assert!(my_league_season.conferences()[0].divisions().is_empty());
    /// ```
    pub fn remove_division(&mut self, conference: usize, division: usize) -> Result<(), String> {
        if !self.weeks.is_empty(){
            return Err(format!(
                "Cannot remove division {} from conference {}: Schedule already generated",
                division, conference
            ));
        }
        let target = self.conference_at_mut(conference)?;
        let teams = target
            .division(division)
            .ok_or_else(|| format!("No division with index {} in conference {}", division, conference))?
            .num_teams();
        if teams > 0 {
            return Err(format!(
                "Cannot remove division {} from conference {}: it still has {} teams",
                division, conference, teams
            ));
        }
        target.divisions_mut().remove(division);
        Ok(())
    }

    /// Place a season team in a division, removing it from whatever division
    /// held it. Errors after the season schedule has been generated.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // A season with one conference of two divisions, team 0 in the first
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new()).unwrap();
    /// let mut conference = LeagueConference::with_name("North");
    /// let mut east = LeagueDivision::with_name("East");
    /// east.add_team(0).unwrap();
    /// conference.add_division(east).unwrap();
    /// conference.add_division(LeagueDivision::with_name("West")).unwrap();
    /// my_league_season.add_conference(conference).unwrap();
    ///
    /// // Move team 0 to the second division
    /// my_league_season.assign_team(0, 0, 1).unwrap();
    /// let conference = &my_league_season.conferences()[0];
    /// assert_eq!(conference.team_division(0), Some(1));
    /// ```
    pub fn assign_team(&mut self, team_id: usize, conference: usize, division: usize) -> Result<(), String> {
        if !self.weeks.is_empty() {
            return Err(format!(
                "Cannot place team {} for season {}: schedule already generated",
                team_id, self.year
            ));
        }
        if !self.teams.contains_key(&team_id) {
            return Err(format!("No season team with ID: {}", team_id));
        }
        let target = self
            .conferences
            .get(conference)
            .ok_or_else(|| format!("No conference with index {}", conference))?
            .division(division)
            .ok_or_else(|| format!("No division with index {} in conference {}", division, conference))?;
        if target.contains_team(team_id) {
            return Ok(());
        }

        // Take the team out of its division, then put it in the new one
        for division in self.conferences.iter_mut().flat_map(|c| c.divisions_mut().iter_mut()) {
            division.teams_mut().retain(|id| *id != team_id);
        }
        self.conferences[conference]
            .division_mut(division)
            .ok_or_else(|| format!("No division with index {} in conference {}", division, conference))?
            .add_team(team_id)
    }

    /// Get a conference by index
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::LeagueConference;
    ///
    /// let mut season = LeagueSeason::new();
    /// season.add_conference(LeagueConference::with_name("AFC"));
    /// let conference = season.conference(0);
    /// assert!(conference.is_some());
    /// ```
    pub fn conference(&self, index: usize) -> Option<&LeagueConference> {
        self.conferences.get(index)
    }

    /// Get a mutable conference by index
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::LeagueConference;
    ///
    /// let mut season = LeagueSeason::new();
    /// season.add_conference(LeagueConference::with_name("AFC"));
    /// let conference = season.conference_mut(0);
    /// assert!(conference.is_some());
    /// ```
    pub fn conference_mut(&mut self, index: usize) -> Option<&mut LeagueConference> {
        self.conferences.get_mut(index)
    }

    /// Find which conference a team belongs to (returns conference index)
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// let mut season = LeagueSeason::new();
    /// let mut conf = LeagueConference::with_name("AFC");
    /// let mut div = LeagueDivision::with_name("East");
    /// div.add_team(0);
    /// conf.add_division(div);
    /// season.add_conference(conf);
    ///
    /// assert_eq!(season.team_conference(0), Some(0));
    /// assert_eq!(season.team_conference(99), None);
    /// ```
    pub fn team_conference(&self, team_id: usize) -> Option<usize> {
        for (conf_index, conference) in self.conferences.iter().enumerate() {
            if conference.contains_team(team_id) {
                return Some(conf_index);
            }
        }
        None
    }

    /// Find which division a team belongs to (returns conference index and division id)
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// let mut season = LeagueSeason::new();
    /// let mut conf = LeagueConference::with_name("AFC");
    /// let mut div = LeagueDivision::with_name("East");
    /// div.add_team(0);
    /// conf.add_division(div);
    /// season.add_conference(conf);
    ///
    /// assert_eq!(season.team_division(0), Some((0, 0)));
    /// assert_eq!(season.team_division(99), None);
    /// ```
    pub fn team_division(&self, team_id: usize) -> Option<(usize, usize)> {
        for (conf_index, conference) in self.conferences.iter().enumerate() {
            if let Some(div_id) = conference.team_division(team_id) {
                return Some((conf_index, div_id));
            }
        }
        None
    }

    /// Check if two teams are in the same division
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// let mut season = LeagueSeason::new();
    /// let mut conf = LeagueConference::new();
    /// let mut div1 = LeagueDivision::new();
    /// div1.add_team(0);
    /// div1.add_team(1);
    /// let mut div2 = LeagueDivision::new();
    /// div2.add_team(2);
    /// div2.add_team(3);
    /// conf.add_division(div1);
    /// conf.add_division(div2);
    /// season.add_conference(conf);
    ///
    /// assert!(season.same_division(0, 1));
    /// assert!(!season.same_division(0, 2));
    /// ```
    pub fn same_division(&self, team1: usize, team2: usize) -> bool {
        match (self.team_division(team1), self.team_division(team2)) {
            (Some((conf1, div1)), Some((conf2, div2))) => conf1 == conf2 && div1 == div2,
            _ => false,
        }
    }

    /// Check if two teams are in the same conference
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// let mut season = LeagueSeason::new();
    ///
    /// // AFC with two divisions
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_east = LeagueDivision::with_name("East");
    /// afc_east.add_team(0);
    /// afc_east.add_team(1);
    /// let mut afc_west = LeagueDivision::with_name("West");
    /// afc_west.add_team(2);
    /// afc_west.add_team(3);
    /// afc.add_division(afc_east);
    /// afc.add_division(afc_west);
    ///
    /// // NFC with one division
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_east = LeagueDivision::with_name("East");
    /// nfc_east.add_team(4);
    /// nfc_east.add_team(5);
    /// nfc.add_division(nfc_east);
    ///
    /// season.add_conference(afc);
    /// season.add_conference(nfc);
    ///
    /// // Teams 0 and 2 are in same conference (AFC) but different divisions
    /// assert!(season.same_conference(0, 2));
    /// // Teams 0 and 4 are in different conferences
    /// assert!(!season.same_conference(0, 4));
    /// ```
    pub fn same_conference(&self, team1: usize, team2: usize) -> bool {
        match (self.team_conference(team1), self.team_conference(team2)) {
            (Some(conf1), Some(conf2)) => conf1 == conf2,
            _ => false,
        }
    }

    /// Borrow the weeks of the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// let my_season_weeks = my_league_season.weeks();
    /// ```
    pub fn weeks(&self) -> &Vec<LeagueSeasonWeek> {
        &self.weeks
    }

    /// Mutably borrow the weeks of the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// let my_season_weeks = my_league_season.weeks_mut();
    /// ```
    pub fn weeks_mut(&mut self) -> &mut Vec<LeagueSeasonWeek> {
        &mut self.weeks
    }

    /// Borrow the playoffs from the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// let my_season_weeks = my_league_season.weeks();
    /// ```
    pub fn playoffs(&self) -> &LeagueSeasonPlayoffs {
        &self.playoffs
    }

    /// Mutably borrow the playoffs from the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// let my_season_weeks = my_league_season.weeks_mut();
    /// ```
    pub fn playoffs_mut(&mut self) -> &mut LeagueSeasonPlayoffs {
        &mut self.playoffs
    }

    /// Determine based on the matchups whether the season has started
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// let my_league_season = LeagueSeason::new();
    /// let started = my_league_season.started();
    /// ```
    pub fn started(&self) -> bool {
        // If no season weeks, then the season hasn't started
        if self.weeks.is_empty() {
            return false;
        }

        // Loop through the season weeks and check if any are started
        for week in self.weeks.iter() {
            if week.started() {
                return true;
            }
        }
        false
    }

    /// Determine whether the regular season is complete
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let complete = raw_league_season.regular_season_complete();
    /// ```
    pub fn regular_season_complete(&self) -> bool {
        // If no season weeks, then the season isn't complete
        if self.weeks.is_empty() {
            return false;
        }

        // Loop through the season weeks and check if any are not complete
        for week in self.weeks.iter() {
            if !week.complete() {
                return false;
            }
        }
        true
    }

    /// Determine whether the season is complete
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::LeagueSeasonRaw;
    ///
    /// let raw_league_season = LeagueSeasonRaw::new();
    /// let complete = raw_league_season.complete();
    /// ```
    pub fn complete(&self) -> bool {
        if !self.regular_season_complete() {
            false
        } else {
            self.playoffs.complete()
        }
    }

    /// Create a default conference structure with a single conference and division
    /// containing all teams. Used when no conferences are defined but schedule
    /// generation is requested.
    fn create_default_conference(&mut self) {
        let mut division = LeagueDivision::with_name("Default");
        for team_id in self.teams.keys() {
            division.add_team(*team_id).expect("default conference has unique team IDs");
        }

        let mut conference = LeagueConference::with_name("Default");
        conference.add_division(division).expect("default conference has a single division");

        self.conferences.clear();
        self.conferences.push(conference);
    }

    /// Check if conference-aware (structured) scheduling is needed
    fn needs_structured_scheduling(&self) -> bool {
        // Need structured scheduling if:
        // 1. Multiple conferences exist
        // 2. Any conference has multiple divisions
        self.conferences.len() > 1
            || self.conferences.iter().any(|c| c.divisions().len() > 1)
    }

    /// Validate schedule options against the league size and sructure
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // A season of 4 teams takes 3 to 9 weeks
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new()).unwrap();
    /// }
    /// let mut options = LeagueSeasonScheduleOptions::new();
    /// options.weeks = Some(9);
    /// assert!(my_league_season.check_schedule_options(&options).is_ok());
    /// options.weeks = Some(10);
    /// assert!(my_league_season.check_schedule_options(&options).is_err());
    /// ```
    pub fn check_schedule_options(&self, options: &LeagueSeasonScheduleOptions) -> Result<(), String> {
        // Divisions within each conference must be of equal size
        for conference in &self.conferences {
            let div_sizes: Vec<usize> = conference.divisions().iter()
                .map(|d| d.num_teams())
                .collect();
            if let Some(&first) = div_sizes.first() {
                if div_sizes.iter().any(|&s| s != first) {
                    return Err(format!(
                        "Conference '{}' has divisions of unequal size: {:?}",
                        conference.name(), div_sizes
                    ));
                }
            }
        }

        // Once the season has conferences, every team must be in a division
        if !self.conferences.is_empty() {
            let unplaced = self
                .teams
                .iter()
                .find(|(id, _)| !self.conferences.iter().any(|c| c.contains_team(**id)));
            if let Some((id, team)) = unplaced {
                return Err(format!("Team {} ({}) is not in any division", id, team.name()));
            }
        }

        // At least 4 teams
        let num_teams = self.teams.len();
        if num_teams < 4 {
            return Err(format!(
                "Less than 4 teams, not enough teams to generate a schedule: {}",
                num_teams
            ));
        }

        // A structured schedule reads only the game counts
        if self.needs_structured_scheduling() {
            return Ok(());
        }

        // A round robin needs an even number of teams
        if !num_teams.is_multiple_of(2) {
            return Err(format!(
                "Odd number of teams, cannot generate a schedule: {}",
                num_teams
            ));
        }

        // The number of weeks must be between the prescribed min and max
        let num_weeks = options.weeks.unwrap_or((num_teams - 1) * 2);
        let max_num_weeks = (num_teams - 1) * 3;
        if num_weeks > max_num_weeks {
            return Err(format!(
                "Schedule can involve teams playing each other team at most 3 times ({} games): {} given",
                max_num_weeks, num_weeks
            ));
        }
        if num_weeks < (num_teams - 1) {
            return Err(format!(
                "Schedule must involve teams playing each other team at least 1 time ({} games): {} given",
                num_teams - 1, num_weeks
            ));
        }

        // The shift must be at most the number of weeks
        if let Some(shift) = options.shift {
            if shift > num_weeks {
                return Err(format!(
                    "Shift ({}) must be less than the number of weeks ({})",
                    shift, num_weeks
                ));
            }
        }
        Ok(())
    }

    /// Generate the season schedule
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// ```
    pub fn generate_schedule(&mut self, options: LeagueSeasonScheduleOptions, rng: &mut impl Rng) -> Result<(), String> {
        // Check to make sure the season has not already started, then the
        // options, before changing anything
        if self.started() {
            return Err("Season has already started, cannot re-generate schedule".to_string());
        }
        self.check_schedule_options(&options)?;

        // If no conferences defined, create default single conference with all teams
        if self.conferences.is_empty() {
            self.create_default_conference();
        }

        // Route to appropriate schedule generation method, keeping the options
        let kept = options.clone();
        if self.needs_structured_scheduling() {
            self.generate_structured_schedule(options, rng)?;
        } else {
            self.generate_round_robin_schedule(options, rng)?;
        }
        self.schedule_options = Some(kept);
        Ok(())
    }

    /// Generate a simple round-robin schedule (existing algorithm)
    fn generate_round_robin_schedule(&mut self, options: LeagueSeasonScheduleOptions, rng: &mut impl Rng) -> Result<(), String> {
        // The options were checked by check_schedule_options
        let num_teams = self.teams.len();
        let num_weeks = options.weeks.unwrap_or((num_teams - 1) * 2);
        let shift = options.shift.unwrap_or(0);

        // If the schedule is already non-empty then empty it before re-gen
        if !self.weeks.is_empty() {
            self.weeks.clear()
        }

        // Generate the vec of team IDs and randomly permute it for a unique schedule
        let mut team_ids: Vec<usize> = self.teams.keys().cloned().collect();
        team_ids.shuffle(rng); // Generate a random permutation of the season team IDs

        // Generate the round-robin schedule using the circle method:
        // - Keep the team at index 0 fixed
        // - Rotate the teams at indices 1 to n-1
        // - Pair: index 0 with index n-1, index 1 with index n-2, etc.
        // This guarantees each pair plays exactly once per cycle of (n-1) rounds
        for week_index in 0..num_weeks {
            // Create a new league season week
            let mut week = LeagueSeasonWeek::new();

            // TODO: Implement the ability to have bye weeks
            let num_matchups = num_teams / 2;

            // Determine which round within the cycle and which cycle we're in
            // Each cycle is (n-1) rounds; in a double round-robin we have 2 cycles
            let round_in_cycle = week_index % (num_teams - 1);
            let cycle = week_index / (num_teams - 1);

            // Build the arrangement for this round using the circle method
            // Team at index 0 stays fixed, others rotate
            let mut arrangement: Vec<usize> = Vec::with_capacity(num_teams);
            arrangement.push(team_ids[0]); // Fixed team
            for i in 0..(num_teams - 1) {
                // Rotate the other teams: for round r, shift by r positions
                let rotated_index = (i + (num_teams - 1) - round_in_cycle) % (num_teams - 1);
                arrangement.push(team_ids[1 + rotated_index]);
            }

            // Create matchups for each pair of teams
            // Pair first with last, second with second-to-last, etc.
            for matchup_index in 0..num_matchups {
                let team1_index = matchup_index;
                let team2_index = num_teams - 1 - matchup_index;

                let team1_id = arrangement[team1_index];
                let team2_id = arrangement[team2_index];

                // Determine home/away based on cycle to balance home games
                // In cycle 0, team1 (lower index) is home; in cycle 1, team2 is home
                // This ensures each pair plays once with each team as home
                let (home_id, away_id) = if cycle.is_multiple_of(2) {
                    (team1_id, team2_id)
                } else {
                    (team2_id, team1_id)
                };

                // Get the home & away short names
                let home_short_name = self.teams.get(&home_id).unwrap().short_name();
                let away_short_name = self.teams.get(&away_id).unwrap().short_name();

                // Create the matchup and add to the week
                let matchup = LeagueSeasonMatchup::new(home_id, away_id, home_short_name, away_short_name, rng);
                week.matchups_mut().push(matchup);
            }

            // Add the week to the season
            self.weeks.push(week);
        }

        // If desired, shift the weeks of the season
        if shift > 0 {
            self.weeks.rotate_right(shift);
        }

        // If desired, randomly permute the weeks of the season
        if let Some(permute) = options.permute {
            if permute {
                self.weeks.shuffle(rng);
            }
        }
        Ok(())
    }

    /// Generate a conference-aware structured schedule
    fn generate_structured_schedule(&mut self, options: LeagueSeasonScheduleOptions, rng: &mut impl Rng) -> Result<(), String> {
        // Clear existing schedule
        if !self.weeks.is_empty() {
            self.weeks.clear();
        }

        // Get scheduling parameters with defaults
        let division_games = options.division_games.unwrap_or(2);
        let conference_games = options.conference_games.unwrap_or(1);
        let cross_conference_games = options.cross_conference_games.unwrap_or(0);

        // Generate all matchups as (home_id, away_id) tuples
        let mut all_matchups: Vec<(usize, usize)> = Vec::new();

        // Phase 1: Division matchups
        let division_matchups = self.generate_division_matchups(division_games, rng)?;
        all_matchups.extend(division_matchups);

        // Phase 2: Conference (non-division) matchups
        let conference_matchups = self.generate_conference_matchups(conference_games, rng)?;
        all_matchups.extend(conference_matchups);

        // Phase 3: Cross-conference matchups
        if cross_conference_games > 0 {
            let cross_conf_matchups = self.generate_cross_conference_matchups(cross_conference_games, rng)?;
            all_matchups.extend(cross_conf_matchups);
        }

        // Phase 4: Interleave matchups into weeks
        self.interleave_matchups(all_matchups, rng)?;

        // Get the shift option value
        let shift = options.shift.unwrap_or(0);
        if shift > 0 && shift <= self.weeks.len() {
            self.weeks.rotate_right(shift);
        }

        // If desired, randomly permute the weeks of the season
        if let Some(true) = options.permute {
            self.weeks.shuffle(rng);
        }

        Ok(())
    }

    /// Generate intra-division matchups using circle method within each division
    fn generate_division_matchups(&self, games_per_opponent: usize, rng: &mut impl Rng) -> Result<Vec<(usize, usize)>, String> {
        let mut matchups = Vec::new();

        for conference in &self.conferences {
            for division in conference.divisions().iter() {
                let teams: Vec<usize> = division.teams().clone();
                let n = teams.len();

                if n < 2 {
                    continue; // Skip divisions with less than 2 teams
                }

                // Generate round-robin matchups within division
                let div_matchups = self.circle_method_matchups(&teams, games_per_opponent, rng)?;
                matchups.extend(div_matchups);
            }
        }

        Ok(matchups)
    }

    /// Generate intra-conference (cross-division) matchups
    fn generate_conference_matchups(&self, games_per_opponent: usize, rng: &mut impl Rng) -> Result<Vec<(usize, usize)>, String> {
        let mut matchups = Vec::new();

        if games_per_opponent == 0 {
            return Ok(matchups);
        }

        for conference in &self.conferences {
            // Get all teams in this conference
            let all_teams = conference.all_teams();

            // For each pair of teams in the same conference but different divisions
            for i in 0..all_teams.len() {
                for j in (i + 1)..all_teams.len() {
                    let team1 = all_teams[i];
                    let team2 = all_teams[j];

                    // Skip if same division (already handled in division matchups)
                    if self.same_division(team1, team2) {
                        continue;
                    }

                    // Generate the specified number of games
                    for cycle in 0..games_per_opponent {
                        // Alternate home/away
                        if cycle % 2 == 0 {
                            matchups.push((team1, team2));
                        } else {
                            matchups.push((team2, team1));
                        }
                    }
                }
            }
        }

        // Shuffle to add variety
        matchups.shuffle(rng);
        Ok(matchups)
    }

    /// Generate cross-conference matchups
    fn generate_cross_conference_matchups(&self, total_games_per_team: usize, rng: &mut impl Rng) -> Result<Vec<(usize, usize)>, String> {
        let mut matchups = Vec::new();

        if self.conferences.len() < 2 || total_games_per_team == 0 {
            return Ok(matchups);
        }

        // Track how many cross-conference games each team has scheduled
        let mut team_cross_conf_games: HashMap<usize, usize> = HashMap::new();
        for team_id in self.teams.keys() {
            team_cross_conf_games.insert(*team_id, 0);
        }

        // Get all possible cross-conference pairs
        let mut possible_pairs: Vec<(usize, usize)> = Vec::new();
        for (i, conf1) in self.conferences.iter().enumerate() {
            for conf2 in self.conferences.iter().skip(i + 1) {
                let teams1 = conf1.all_teams();
                let teams2 = conf2.all_teams();

                for t1 in &teams1 {
                    for t2 in &teams2 {
                        possible_pairs.push((*t1, *t2));
                    }
                }
            }
        }

        // Shuffle pairs for randomness
        possible_pairs.shuffle(rng);

        // Greedily assign cross-conference games
        for (team1, team2) in possible_pairs {
            let games1 = *team_cross_conf_games.get(&team1).unwrap_or(&0);
            let games2 = *team_cross_conf_games.get(&team2).unwrap_or(&0);

            if games1 < total_games_per_team && games2 < total_games_per_team {
                // Randomly decide home/away
                if rng.gen::<bool>() {
                    matchups.push((team1, team2));
                } else {
                    matchups.push((team2, team1));
                }
                *team_cross_conf_games.get_mut(&team1).unwrap() += 1;
                *team_cross_conf_games.get_mut(&team2).unwrap() += 1;
            }
        }

        Ok(matchups)
    }

    /// Apply circle method to generate round-robin matchups for a set of teams
    fn circle_method_matchups(&self, teams: &[usize], games_per_opponent: usize, rng: &mut impl Rng) -> Result<Vec<(usize, usize)>, String> {
        let mut matchups = Vec::new();
        let n = teams.len();

        if n < 2 {
            return Ok(matchups);
        }

        // Shuffle teams for variety
        let mut team_ids = teams.to_vec();
        team_ids.shuffle(rng);

        let num_rounds = n - 1;
        let num_matchups_per_round = n / 2;

        // Generate games_per_opponent cycles of round-robin
        for cycle in 0..games_per_opponent {
            for round in 0..num_rounds {
                // Build arrangement using circle method
                let mut arrangement: Vec<usize> = Vec::with_capacity(n);
                arrangement.push(team_ids[0]); // Fixed team
                for i in 0..(n - 1) {
                    let rotated_index = (i + (n - 1) - round) % (n - 1);
                    arrangement.push(team_ids[1 + rotated_index]);
                }

                // Create matchups
                for m in 0..num_matchups_per_round {
                    let team1 = arrangement[m];
                    let team2 = arrangement[n - 1 - m];

                    // Alternate home/away based on cycle
                    if cycle % 2 == 0 {
                        matchups.push((team1, team2));
                    } else {
                        matchups.push((team2, team1));
                    }
                }
            }
        }

        Ok(matchups)
    }

    /// Interleave matchups into weeks, avoiding long road trips
    fn interleave_matchups(&mut self, matchups: Vec<(usize, usize)>, rng: &mut impl Rng) -> Result<(), String> {
        if matchups.is_empty() {
            return Ok(());
        }

        let num_teams = self.teams.len();
        let _matchups_per_week = num_teams / 2;

        // Track home/away streaks and which matchups are scheduled
        let mut remaining_matchups: Vec<(usize, usize)> = matchups;
        remaining_matchups.shuffle(rng); // Shuffle for variety

        let mut team_away_streak: HashMap<usize, usize> = HashMap::new();
        let mut team_home_streak: HashMap<usize, usize> = HashMap::new();
        for id in self.teams.keys() {
            team_away_streak.insert(*id, 0);
            team_home_streak.insert(*id, 0);
        }

        while !remaining_matchups.is_empty() {
            let mut week = LeagueSeasonWeek::new();
            let mut teams_scheduled_this_week: HashSet<usize> = HashSet::new();
            let mut matchups_this_week: Vec<usize> = Vec::new(); // indices into remaining_matchups

            // Greedily select matchups for this week
            for (index, (home_id, away_id)) in remaining_matchups.iter().enumerate() {
                // Skip if either team already scheduled this week
                if teams_scheduled_this_week.contains(home_id) || teams_scheduled_this_week.contains(away_id) {
                    continue;
                }

                // Check road trip constraint (no more than 2 consecutive away games)
                let away_streak = *team_away_streak.get(away_id).unwrap_or(&0);
                if away_streak >= 2 {
                    // Check if there's an alternative where this team is home
                    // For now, we'll allow it but prefer not to
                    // This could be improved with backtracking
                }

                // Schedule this matchup
                teams_scheduled_this_week.insert(*home_id);
                teams_scheduled_this_week.insert(*away_id);
                matchups_this_week.push(index);

                if teams_scheduled_this_week.len() >= num_teams {
                    break; // Week is full
                }
            }

            // If we couldn't schedule any matchups but there are still remaining, force one
            if matchups_this_week.is_empty() && !remaining_matchups.is_empty() {
                matchups_this_week.push(0);
                let (home_id, away_id) = remaining_matchups[0];
                teams_scheduled_this_week.insert(home_id);
                teams_scheduled_this_week.insert(away_id);
            }

            // Create matchups and update streaks
            // Sort indices in reverse so we can remove from end first
            matchups_this_week.sort_by(|a, b| b.cmp(a));
            for index in matchups_this_week {
                let (home_id, away_id) = remaining_matchups.remove(index);

                // Get team short names
                let home_short_name = self.teams.get(&home_id).unwrap().short_name();
                let away_short_name = self.teams.get(&away_id).unwrap().short_name();

                // Create matchup
                let matchup = LeagueSeasonMatchup::new(home_id, away_id, home_short_name, away_short_name, rng);
                week.matchups_mut().push(matchup);

                // Update streaks
                *team_home_streak.get_mut(&home_id).unwrap() += 1;
                *team_away_streak.get_mut(&home_id).unwrap() = 0;
                *team_away_streak.get_mut(&away_id).unwrap() += 1;
                *team_home_streak.get_mut(&away_id).unwrap() = 0;
            }

            self.weeks.push(week);

            // Safety: prevent infinite loop
            if self.weeks.len() > num_teams * 10 {
                return Err("Failed to generate valid schedule - too many weeks".to_string());
            }
        }

        Ok(())
    }

    /// Computes the season standings sorted in descending order, mapping
    /// team IDs to their season record
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Compute the standings
    /// let standings = my_league_season.standings();
    /// ```
    pub fn standings(&self) -> Vec<(usize, LeagueTeamRecord)> {
        // Compute each team's record
        let mut standings: Vec<(usize, LeagueTeamRecord)> = Vec::new();
        for id in self.teams.keys() {
            let matchups = match self.team_matchups(*id) {
                Ok(m) => m,
                Err(_) => continue
            };
            standings.push((*id, matchups.record()));
        }

        // Sort by win percentage (descending), then by wins (descending), then by team ID
        standings.sort_by(|a, b| {
            let (id_a, rec_a) = a;
            let (id_b, rec_b) = b;

            // Calculate win percentage (wins + 0.5*ties) / total games
            let games_a = rec_a.wins() + rec_a.losses() + rec_a.ties();
            let games_b = rec_b.wins() + rec_b.losses() + rec_b.ties();

            // Avoid division by zero
            let pct_a = if games_a > 0 {
                (*rec_a.wins() as f64 + 0.5 * *rec_a.ties() as f64) / games_a as f64
            } else {
                0.0
            };
            let pct_b = if games_b > 0 {
                (*rec_b.wins() as f64 + 0.5 * *rec_b.ties() as f64) / games_b as f64
            } else {
                0.0
            };

            // Sort by win percentage (descending)
            match pct_b.partial_cmp(&pct_a) {
                Some(std::cmp::Ordering::Equal) | None => {}
                Some(ord) => return ord,
            }

            // Tiebreaker: wins (descending)
            match rec_b.wins().cmp(rec_a.wins()) {
                std::cmp::Ordering::Equal => {}
                ord => return ord,
            }

            // Final tiebreaker: team ID (ascending for consistency)
            id_a.cmp(id_b)
        });

        standings
    }

    /// Computes the division standings for a specific division
    ///
    /// ### Arguments
    /// * `conf_index` - The conference index (position in conferences Vec)
    /// * `div_id` - The division ID (key in conference's divisions BTreeMap)
    ///
    /// ### Returns
    /// * `Ok(Vec<(usize, LeagueTeamRecord)>)` - Division standings sorted by record
    /// * `Err(String)` - If conference or division doesn't exist
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Compute the division standings
    /// let afc_east_standings = my_league_season.division_standings(0, 0);
    /// if let Err(ref e) = afc_east_standings {
    ///     println!("{}", e);
    /// }
    /// assert!(afc_east_standings.is_ok());
    /// ```
    pub fn division_standings(&self, conf_index: usize, div_id: usize) -> Result<Vec<(usize, LeagueTeamRecord)>, String> {
        // Get the conference
        let conference = self.conferences.get(conf_index)
            .ok_or_else(|| format!("Conference index {} does not exist", conf_index))?;

        // Get the division
        let division = conference.division(div_id)
            .ok_or_else(|| format!("Division {} does not exist in conference {}", div_id, conf_index))?;

        // Get all standings and filter to this division's teams
        let all_standings = self.standings();
        let division_teams: HashSet<usize> = division.teams().iter().cloned().collect();

        let standings: Vec<(usize, LeagueTeamRecord)> = all_standings
            .into_iter()
            .filter(|(id, _)| division_teams.contains(id))
            .collect();

        Ok(standings)
    }

    /// Computes the conference standings for a specific conference
    ///
    /// ### Arguments
    /// * `conf_index` - The conference index (position in conferences Vec)
    ///
    /// ### Returns
    /// * `Ok(Vec<(usize, LeagueTeamRecord)>)` - Conference standings sorted by record
    /// * `Err(String)` - If conference doesn't exist
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Compute the conference standings
    /// let nfc_standings = my_league_season.conference_standings(1);
    /// assert!(nfc_standings.is_ok());
    /// ```
    pub fn conference_standings(&self, conf_index: usize) -> Result<Vec<(usize, LeagueTeamRecord)>, String> {
        // Get the conference
        let conference = self.conferences.get(conf_index)
            .ok_or_else(|| format!("Conference index {} does not exist", conf_index))?;

        // Get all teams in the conference
        let conference_teams: HashSet<usize> = conference.all_teams().into_iter().collect();

        // Get all standings and filter to this conference's teams
        let all_standings = self.standings();

        let standings: Vec<(usize, LeagueTeamRecord)> = all_standings
            .into_iter()
            .filter(|(id, _)| conference_teams.contains(id))
            .collect();

        Ok(standings)
    }

    /// Computes a team's record against division opponents only
    ///
    /// ### Arguments
    /// * `team_id` - The team ID to compute division record for
    ///
    /// ### Returns
    /// * `Ok(LeagueTeamRecord)` - The team's record against division opponents
    /// * `Err(String)` - If team doesn't exist or has no division assignment
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate the season schedule and simulate the season
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Calculate team 2's division record
    /// let record = my_league_season.division_record(2);
    /// assert!(record.is_ok());
    /// ```
    pub fn division_record(&self, team_id: usize) -> Result<LeagueTeamRecord, String> {
        // Find team's division
        let (conf_index, div_id) = self.team_division(team_id)
            .ok_or_else(|| format!("Team {} has no division assignment", team_id))?;

        // Get division teams
        let division = self.conferences.get(conf_index)
            .and_then(|c| c.division(div_id))
            .ok_or_else(|| format!("Division not found for team {}", team_id))?;

        let division_teams: HashSet<usize> = division.teams().iter().cloned().collect();

        // Compute record against division opponents
        let mut record = LeagueTeamRecord::new();

        for week in &self.weeks {
            for matchup in week.matchups() {
                if !matchup.context().game_over() {
                    continue;
                }

                let home = *matchup.home_team();
                let away = *matchup.away_team();

                // Check if this is a division game involving our team
                let is_our_game = home == team_id || away == team_id;
                let opponent = if home == team_id { away } else { home };
                let is_division_game = division_teams.contains(&opponent);

                if is_our_game && is_division_game {
                    match matchup.result(team_id) {
                        Some(FootballMatchupResult::Win) => {
                            record.increment_wins(1);
                        }
                        Some(FootballMatchupResult::Loss) => {
                            record.increment_losses(1);
                        }
                        Some(FootballMatchupResult::Tie) => {
                            record.increment_ties(1);
                        }
                        None => {}
                    }
                }
            }
        }

        Ok(record)
    }

    /// Computes a team's record against conference opponents only
    ///
    /// ### Arguments
    /// * `team_id` - The team ID to compute conference record for
    ///
    /// ### Returns
    /// * `Ok(LeagueTeamRecord)` - The team's record against conference opponents
    /// * `Err(String)` - If team doesn't exist or has no conference assignment
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate the season schedule and simulate the season
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Calculate team 1's conference record
    /// let record = my_league_season.conference_record(1);
    /// assert!(record.is_ok());
    /// ```
    pub fn conference_record(&self, team_id: usize) -> Result<LeagueTeamRecord, String> {
        // Find team's conference
        let conf_index = self.team_conference(team_id)
            .ok_or_else(|| format!("Team {} has no conference assignment", team_id))?;

        // Get conference teams
        let conference = self.conferences.get(conf_index)
            .ok_or_else(|| format!("Conference not found for team {}", team_id))?;

        let conference_teams: HashSet<usize> = conference.all_teams().into_iter().collect();

        // Compute record against conference opponents
        let mut record = LeagueTeamRecord::new();

        for week in &self.weeks {
            for matchup in week.matchups() {
                if !matchup.context().game_over() {
                    continue;
                }

                let home = *matchup.home_team();
                let away = *matchup.away_team();

                // Check if this is a conference game involving our team
                let is_our_game = home == team_id || away == team_id;
                let opponent = if home == team_id { away } else { home };
                let is_conference_game = conference_teams.contains(&opponent);

                if is_our_game && is_conference_game {
                    match matchup.result(team_id) {
                        Some(FootballMatchupResult::Win) => {
                            record.increment_wins(1);
                        }
                        Some(FootballMatchupResult::Loss) => {
                            record.increment_losses(1);
                        }
                        Some(FootballMatchupResult::Tie) => {
                            record.increment_ties(1);
                        }
                        None => {}
                    }
                }
            }
        }

        Ok(record)
    }

    /// Generates the current playoff picture for the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new());
    /// }
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.num_playoff_teams = 2;
    /// let picture = my_league_season.playoff_picture(&options).unwrap();
    /// assert!(!picture.by_conference());
    /// assert_eq!(picture.num_playoff_teams(), 2);
    /// ```
    pub fn playoff_picture(&self, options: &LeagueSeasonPlayoffOptions) -> Result<playoffs::picture::PlayoffPicture, String> {
        PlayoffPicture::from_season(self, options)
    }

    /// Determine of a team participated in the playoffs
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Create a season and add a team
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    ///
    /// // Check if that team is in the playoffs
    /// let in_playoffs = my_league_season.team_in_playoffs(0);
    /// assert!(in_playoffs.is_ok());
    /// assert!(!in_playoffs.unwrap());
    /// ```
    pub fn team_in_playoffs(&self, team_id: usize) -> Result<bool, String> {
        if !self.team_exists(team_id) {
            return Err(format!("No season team with ID: {}", team_id));
        }
        Ok(self.playoffs.team_in_playoffs(team_id))
    }

    /// Get the team's season result for this season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // A season of 4 teams, its regular season played
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new()).unwrap();
    /// }
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
    /// my_league_season.sim_regular_season(&mut rng).unwrap();
    ///
    /// // Six games each, and no playoffs yet
    /// let result = my_league_season.team_result(0).unwrap();
    /// let record = result.record();
    /// assert_eq!(record.wins() + record.losses() + record.ties(), 6);
    /// assert!(!result.playoffs_generated());
    /// assert!(result.playoff_status().is_none());
    /// ```
    pub fn team_result(&self, team_id: usize) -> Result<LeagueTeamSeasonResult, String> {
        let record = self.team_matchups(team_id)?.record();
        let playoff_status = if self.playoffs.team_in_playoffs(team_id) {
            Some(self.playoffs.team_status(team_id)?)
        } else {
            None
        };
        Ok(LeagueTeamSeasonResult {
            year: self.year,
            record,
            playoff_record: self.playoff_record(team_id)?,
            playoffs_generated: self.playoffs.num_teams() > 0,
            playoff_status,
        })
    }

    /// Compute a team's playoff record
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::matchup::LeagueTeamRecord;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate the playoffs
    /// my_league_season.sim_playoffs(&mut rng);
    ///
    /// // Compute a team's playoff record
    /// let record = my_league_season.playoff_record(0);
    /// assert!(record.is_ok());
    /// ```
    pub fn playoff_record(&self, team_id: usize) -> Result<LeagueTeamRecord, String> {
        if self.team_in_playoffs(team_id)? {
            self.playoffs.record(team_id)
        } else {
            // Technically should be unreachable
            Ok(LeagueTeamRecord::new())
        }
    }

    /// Check if a team made it to the championship game this season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Create a season and add a team
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    ///
    /// // Determine if that team is in the shampionship
    /// let in_championship = my_league_season.team_in_championship(0);
    /// assert!(in_championship.is_ok());
    /// assert!(!in_championship.unwrap());
    /// ```
    pub fn team_in_championship(&self, team_id: usize) -> Result<bool, String> {
        if self.team_in_playoffs(team_id)? {
            self.playoffs.in_championship(team_id)
        } else {
            Ok(false)
        }
    }

    /// Get a team's playoff status
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Create a season and add a team
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    ///
    /// // A team not in the playoffs has no playoff status
    /// assert!(my_league_season.team_playoff_status(0).is_err());
    /// ```
    pub fn team_playoff_status(&self, team_id: usize) -> Result<playoffs::PlayoffTeamStatus, String> {
        if !self.team_exists(team_id) {
            return Err(format!("No season team with ID: {}", team_id));
        }
        self.playoffs.team_status(team_id)
    }

    /// Check if a team won the championship this season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Create a season and add a team
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    ///
    /// // Determine if that team won the shampionship
    /// let won_championship = my_league_season.team_won_championship(0);
    /// assert!(won_championship.is_ok());
    /// assert!(!won_championship.unwrap());
    /// ```
    pub fn team_won_championship(&self, team_id: usize) -> Result<bool, String> {
        if self.team_in_playoffs(team_id)? {
            if let Some(champion_id) = self.playoffs.champion() {
                return Ok(champion_id == team_id);
            }
        }
        Ok(false)
    }

    /// For a conference, get the indices of that conference's playoff teams
    fn conference_playoff_seeds(
        &self,
        conf_index: usize,
        playoff_teams_per_conference: usize,
        division_winners_guaranteed: bool,
    ) -> Result<Vec<usize>, String> {
        let conference = self.conferences.get(conf_index)
            .ok_or_else(|| format!("Conference {} not found", conf_index))?;

        // Get conference standings
        let conf_standings = self.conference_standings(conf_index)?;

        // Determine division winners if guaranteed spots
        let mut division_winners: Vec<usize> = Vec::new();
        if division_winners_guaranteed {
            for (div_id, _) in conference.divisions().iter().enumerate() {
                let div_standings = self.division_standings(conf_index, div_id)?;
                if let Some((winner_id, _)) = div_standings.first() {
                    division_winners.push(*winner_id);
                }
            }
        }

        // Build playoff teams for this conference
        let mut conf_playoff_teams: Vec<usize> = Vec::new();

        // First, add division winners (in order of their conference standing)
        let mut sorted_div_winners: Vec<(usize, usize)> = division_winners
            .iter()
            .filter_map(|&winner_id| {
                conf_standings
                    .iter()
                    .position(|(id, _)| *id == winner_id)
                    .map(|pos| (pos, winner_id))
            })
            .collect();
        sorted_div_winners.sort_by_key(|(pos, _)| *pos);

        for (_, winner_id) in sorted_div_winners {
            if conf_playoff_teams.len() < playoff_teams_per_conference {
                conf_playoff_teams.push(winner_id);
            }
        }

        // Fill remaining spots with wild cards (best records not already in)
        for (team_id, _record) in conf_standings.iter() {
            if conf_playoff_teams.len() >= playoff_teams_per_conference {
                break;
            }
            if !conf_playoff_teams.contains(team_id) {
                conf_playoff_teams.push(*team_id);
            }
        }

        Ok(conf_playoff_teams)
    }

    /// Check whether `generate_playoffs` would accept the given playoff
    /// options for the season's teams and conferences, without generating
    /// anything
    ///
    /// The state of the season is not checked (the regular season need not be
    /// complete, nor the playoffs unstarted), so options can be checked while
    /// they are chosen, before the season is played. `generate_playoffs` runs
    /// this check before it changes anything.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new());
    /// }
    ///
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.num_playoff_teams = 4;
    /// assert!(my_league_season.check_playoff_options(&options).is_ok());
    ///
    /// options.num_playoff_teams = 5;
    /// let res = my_league_season.check_playoff_options(&options);
    /// assert_eq!(res, Err(String::from("Cannot have more playoff teams (5) than season teams (4)")));
    /// ```
    pub fn check_playoff_options(&self, options: &LeagueSeasonPlayoffOptions) -> Result<(), String> {
        // Conference brackets apply only when there are several conferences
        if options.use_conference_brackets && self.conferences.len() > 1 {
            let playoff_teams_per_conference = options.playoff_teams_per_conference;

            // Each conference bracket needs at least 2 teams
            if playoff_teams_per_conference < 2 {
                return Err(format!(
                    "Playoffs must have at least 2 teams per conference, got {}",
                    playoff_teams_per_conference
                ));
            }

            // Each conference must have an equal number of teams
            let conf_sizes: Vec<usize> = self.conferences.iter()
                .map(|c| c.num_teams())
                .collect();
            if let Some(&first) = conf_sizes.first() {
                if conf_sizes.iter().any(|&s| s != first) {
                    return Err(format!(
                        "Conferences have unequal number of teams: {:?}",
                        conf_sizes
                    ));
                }
            }

            // Each conference must have enough teams
            for (conf_index, conference) in self.conferences.iter().enumerate() {
                let conf_team_count = conference.num_teams();
                if playoff_teams_per_conference > conf_team_count {
                    let conf_name = if conference.name().is_empty() {
                        format!("{}", conf_index + 1)
                    } else {
                        conference.name().to_string()
                    };
                    return Err(format!(
                        "Cannot have {} playoff teams in conference {} which only has {} teams",
                        playoff_teams_per_conference,
                        conf_name,
                        conf_team_count
                    ));
                }
            }
        } else {
            let num_playoff_teams = options.num_playoff_teams;
            if num_playoff_teams < 2 {
                return Err(format!("Playoffs must have at least 2 teams, got {}", num_playoff_teams));
            }
            if num_playoff_teams > self.teams.len() {
                return Err(format!(
                    "Cannot have more playoff teams ({}) than season teams ({})",
                    num_playoff_teams, self.teams.len()
                ));
            }
        }
        Ok(())
    }

    /// Generate the playoffs using the league's stored playoff options
    ///
    /// ### Example (single bracket)
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(options).unwrap();
    /// let res = my_league_season.generate_playoffs(&mut rng);
    /// assert!(res.is_ok());
    /// ```
    ///
    /// ### Example (conference brackets)
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate schedule and simulate
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate conference playoffs (2 teams per conference)
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.use_conference_brackets = true;
    /// options.playoff_teams_per_conference = 2;
    /// options.division_winners_guaranteed = true;
    /// my_league_season.set_playoff_options(options).unwrap();
    /// let res = my_league_season.generate_playoffs(&mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn generate_playoffs(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        let options = self.playoff_options.clone().ok_or_else(|| {
            format!("Cannot generate playoffs: No playoff options set for season {}", self.year)
        })?;
        self.playoffs = self.new_playoffs(options, rng)?;
        Ok(())
    }

    /// Generate a preview of the playoff bracket without updating the season.
    /// Used primarily for display purposes.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // A season of 4 teams, played to the end of the regular season
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new()).unwrap();
    /// }
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
    /// my_league_season.sim_regular_season(&mut rng).unwrap();
    ///
    /// // Preview a 4-team playoff: the season has no playoffs yet
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.num_playoff_teams = 4;
    /// let preview = my_league_season.preview_playoffs(&options).unwrap();
    /// assert_eq!(preview.num_teams(), 4);
    /// assert!(!my_league_season.playoffs().started());
    /// ```
    pub fn preview_playoffs(&self, options: &LeagueSeasonPlayoffOptions) -> Result<LeagueSeasonPlayoffs, String> {
        self.new_playoffs(options.clone(), &mut SmallRng::seed_from_u64(0))
    }

    /// Main helper method for generating the playoffs
    fn new_playoffs(&self, options: LeagueSeasonPlayoffOptions, rng: &mut impl Rng) -> Result<LeagueSeasonPlayoffs, String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot generate playoffs: Regular season is not complete"));
        }

        // Ensure the playoffs have not already started
        if self.playoffs.started() {
            return Err(String::from("Cannot generate playoffs: Playoffs have already started"));
        }

        // Ensure the options suit the season's teams and conferences
        self.check_playoff_options(&options)?;

        // Determine whether to use conference brackets
        let use_conferences = options.use_conference_brackets && self.conferences.len() > 1;

        // Build the new playoffs apart from the season's, so that a failure
        // leaves the season unchanged
        let mut playoffs = LeagueSeasonPlayoffs::new();

        if use_conferences {
            // Multi-conference path
            let playoff_teams_per_conference = options.playoff_teams_per_conference;
            let division_winners_guaranteed = options.division_winners_guaranteed;

            // Process each conference
            for conf_index in 0..self.conferences.len() {
                // Seed the conference's playoff teams
                let conf_playoff_teams = self.conference_playoff_seeds(
                    conf_index,
                    playoff_teams_per_conference,
                    division_winners_guaranteed
                )?;

                // Add teams to conference bracket
                for team_id in conf_playoff_teams {
                    let team = self.teams.get(&team_id)
                        .ok_or_else(|| format!("Team {} not found", team_id))?;
                    let short_name = team.short_name();
                    playoffs.add_team(team_id, short_name, Some(conf_index))?;
                }
            }
        } else {
            // Single-bracket path
            let num_playoff_teams = options.num_playoff_teams;

            // Get the standings and select the top teams
            let standings = self.standings();

            // Add the top teams to the playoffs in seed order
            for (i, (team_id, _)) in standings.iter().enumerate() {
                if i >= num_playoff_teams {
                    break;
                }

                // Get the team's short name for the playoff bracket
                let team = match self.teams.get(team_id) {
                    Some(t) => t,
                    None => return Err(format!("Team {} not found in season", team_id))
                };
                let short_name = team.short_name();

                // Add the team to the playoffs
                playoffs.add_team(*team_id, short_name, None)?;
            }
        }

        // Generate the first round
        playoffs.gen_next_playoff_round(rng)?;
        Ok(playoffs)
    }

    /// Generate the next playoff round
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams, simulate the first round
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// let _ = my_league_season.generate_playoffs(&mut rng);
    /// let _ = my_league_season.sim_playoff_round(0, &mut rng);
    ///
    /// // Generate the next round of the playoffs
    /// let res = my_league_season.generate_next_playoff_round(&mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn generate_next_playoff_round(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        // Ensure the playoffs have started, are set up, are not complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot generate playoff round: Regular season is not complete"));
        }
        if self.playoffs.num_teams() < 2 {
            return Err(String::from("Cannot generate playoff round: Playoffs have not been initialized"));
        }
        if self.playoffs.complete() {
            return Err(String::from("Cannot generate playoff round: Playoffs are already complete"));
        }

        // Ensure all current rounds across all conference brackets are complete
        for conference_rounds in self.playoffs.conference_brackets().values() {
            if let Some(current_round) = conference_rounds.last() {
                if !current_round.complete() {
                    return Err(String::from("Cannot generate next round: Current round is not complete"));
                }
            }
        }

        // Ensure the current winners bracket round is complete
        if self.playoffs.is_conference_playoff() && self.playoffs.conference_brackets_complete() {
            if let Some(round) = self.playoffs.winners_bracket().last() {
                if !round.complete() {
                    return Err(
                        String::from(
                            "Cannot generate next round: Current winners bracket round is not complete"
                        )
                    )
                }
            }
        }

        // Generate the next round
        self.playoffs.gen_next_playoff_round(rng)
    }

    /// Simulate a playoff matchup in a specific conference bracket
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate the first playoff matchup in conference bracket 0
    /// let res = my_league_season.sim_playoff_matchup(0, 0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_playoff_matchup(&mut self, conference: usize, round: usize, matchup: usize, rng: &mut impl Rng) -> Result<Game, String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate playoff matchup: Regular season is not complete"));
        }

        // Ensure the playoffs have started
        let bracket = self.playoffs.conference_bracket(conference)
            .ok_or_else(|| format!("Cannot simulate playoff matchup: Conference bracket {} not found", conference))?;
        if bracket.is_empty() {
            return Err(String::from("Cannot simulate playoff matchup: Playoffs have not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match bracket.get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous playoff round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate playoff round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the playoff round
        let playoff_round = match self.playoffs.conference_bracket_mut(conference)
            .and_then(|b| b.get_mut(round)) {
            Some(r) => r,
            None => return Err(format!("No such playoff round: {}", round))
        };

        // Get the matchup
        let playoff_matchup = match playoff_round.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup {} in playoff round {}", matchup, round))
        };

        // Ensure the matchup is not already complete
        if playoff_matchup.context().game_over() {
            return Err(format!("Playoff round {} matchup {} is already complete", round, matchup));
        }

        // Get the home and away teams
        let home_id = *playoff_matchup.home_team();
        let away_id = *playoff_matchup.away_team();

        let home_team = match self.teams.get(&home_id) {
            Some(t) => t,
            None => return Err(format!("Playoff matchup references nonexistent home team ID: {}", home_id))
        };
        let away_team = match self.teams.get(&away_id) {
            Some(t) => t,
            None => return Err(format!("Playoff matchup references nonexistent away team ID: {}", away_id))
        };

        // Simulate the matchup
        let mut game = Game::new();
        let simulator = GameSimulator::new();
        let context = match simulator.sim_game(
            home_team, away_team,
            playoff_matchup.context().clone(),
            &mut game, rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating playoff matchup: {}", e))
        };

        // Update the matchup context and stats
        *playoff_matchup.context_mut() = context;
        *playoff_matchup.home_stats_mut() = Some(game.home_stats());
        *playoff_matchup.away_stats_mut() = Some(game.away_stats());
        Ok(game)
    }

    /// Simulate a winners bracket matchup
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate schedule and simulate regular season
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate conference playoffs and simulate all conference brackets
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.use_conference_brackets = true;
    /// options.playoff_teams_per_conference = 2;
    /// options.division_winners_guaranteed = true;
    /// my_league_season.set_playoff_options(options).unwrap();
    /// let _ = my_league_season.generate_playoffs(&mut rng);
    /// let _ = my_league_season.sim_playoff_round(0, &mut rng);
    ///
    /// // Generate the winners bracket
    /// let _ = my_league_season.generate_next_playoff_round(&mut rng);
    ///
    /// // Simulate the first winners bracket matchup
    /// let res = my_league_season.sim_winners_bracket_matchup(0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_winners_bracket_matchup(&mut self, round: usize, matchup: usize, rng: &mut impl Rng) -> Result<Game, String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate winners bracket matchup: Regular season is not complete"));
        }

        // Ensure this is a conference playoff with a winners bracket
        if !self.playoffs.is_conference_playoff() {
            return Err(String::from("Cannot simulate winners bracket: Not a conference playoff"));
        }

        // Ensure the winners bracket has started
        if self.playoffs.winners_bracket().is_empty() {
            return Err(String::from("Cannot simulate winners bracket matchup: Winners bracket has not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match self.playoffs.winners_bracket().get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous winners bracket round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate winners bracket round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the round
        let playoff_round = match self.playoffs.winners_bracket_mut().get_mut(round) {
            Some(r) => r,
            None => return Err(format!("No such winners bracket round: {}", round))
        };

        // Get the matchup
        let playoff_matchup = match playoff_round.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup {} in winners bracket round {}", matchup, round))
        };

        // Ensure the matchup is not already complete
        if playoff_matchup.context().game_over() {
            return Err(format!("Winners bracket round {} matchup {} is already complete", round, matchup));
        }

        // Get the home and away teams
        let home_id = *playoff_matchup.home_team();
        let away_id = *playoff_matchup.away_team();

        let home_team = match self.teams.get(&home_id) {
            Some(t) => t,
            None => return Err(format!("Winners bracket matchup references nonexistent home team ID: {}", home_id))
        };
        let away_team = match self.teams.get(&away_id) {
            Some(t) => t,
            None => return Err(format!("Winners bracket matchup references nonexistent away team ID: {}", away_id))
        };

        // Simulate the matchup
        let mut game = Game::new();
        let simulator = GameSimulator::new();
        let context = match simulator.sim_game(
            home_team, away_team,
            playoff_matchup.context().clone(),
            &mut game, rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating winners bracket matchup: {}", e))
        };

        // Update the matchup context and stats
        *playoff_matchup.context_mut() = context;
        *playoff_matchup.home_stats_mut() = Some(game.home_stats());
        *playoff_matchup.away_stats_mut() = Some(game.away_stats());
        Ok(game)
    }

    /// Simulate a single play of a winners bracket playoff matchup
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate schedule and simulate regular season
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate conference playoffs and simulate all conference brackets
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.use_conference_brackets = true;
    /// options.playoff_teams_per_conference = 2;
    /// options.division_winners_guaranteed = true;
    /// my_league_season.set_playoff_options(options).unwrap();
    /// let _ = my_league_season.generate_playoffs(&mut rng);
    /// let _ = my_league_season.sim_playoff_round(0, &mut rng);
    ///
    /// // Generate the winners bracket
    /// let _ = my_league_season.generate_next_playoff_round(&mut rng);
    ///
    /// // Simulate a single play of the first winners bracket matchup
    /// let res = my_league_season.sim_winners_bracket_play(0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_winners_bracket_play(&mut self, round: usize, matchup: usize, rng: &mut impl Rng) -> Result<Option<Game>, String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate winners bracket play: Regular season is not complete"));
        }

        // Ensure this is a conference playoff with a winners bracket
        if !self.playoffs.is_conference_playoff() {
            return Err(String::from("Cannot simulate winners bracket: Not a conference playoff"));
        }

        // Ensure the winners bracket has started
        if self.playoffs.winners_bracket().is_empty() {
            return Err(String::from("Cannot simulate winners bracket play: Winners bracket has not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match self.playoffs.winners_bracket().get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous winners bracket round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate winners bracket round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the round
        let playoff_round = match self.playoffs.winners_bracket_mut().get_mut(round) {
            Some(r) => r,
            None => return Err(format!("No such winners bracket round: {}", round))
        };

        // Get the matchup
        let playoff_matchup = match playoff_round.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup {} in winners bracket round {}", matchup, round))
        };

        // Ensure the matchup is not already complete
        if playoff_matchup.context().game_over() {
            return Err(format!("Winners bracket round {} matchup {} is already complete", round, matchup));
        }

        // Get the home and away teams
        let home_id = *playoff_matchup.home_team();
        let away_id = *playoff_matchup.away_team();

        let home_team = match self.teams.get(&home_id) {
            Some(t) => t,
            None => return Err(format!("Winners bracket matchup references nonexistent home team ID: {}", home_id))
        };
        let away_team = match self.teams.get(&away_id) {
            Some(t) => t,
            None => return Err(format!("Winners bracket matchup references nonexistent away team ID: {}", away_id))
        };

        // Create a new game if game has not started, or get existing game
        if playoff_matchup.game().is_none() {
            *playoff_matchup.game_mut() = Some(Game::new());
        }

        // Simulate the next play
        let simulator = GameSimulator::new();
        let context = match simulator.sim_play(
            home_team, away_team,
            playoff_matchup.context().clone(),
            playoff_matchup.game_mut().as_mut().unwrap(),
            rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating winners bracket play: {}", e))
        };

        // If game is over, archive game stats, clear game, update context
        if context.game_over() {
            *playoff_matchup.home_stats_mut() = Some(
                playoff_matchup.game().as_ref().ok_or(
                    "Failed to archive home stats for winners bracket game"
                )?.home_stats()
            );
            *playoff_matchup.away_stats_mut() = Some(
                playoff_matchup.game().as_ref().ok_or(
                    "Failed to archive away stats for winners bracket game"
                )?.away_stats()
            );
            *playoff_matchup.context_mut() = context;
            return Ok(playoff_matchup.take_game());
        }
        *playoff_matchup.context_mut() = context;
        Ok(None)
    }

    /// Simulate a single play of a playoff matchup in a specific conference bracket
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate a single play of the first playoff matchup
    /// let res = my_league_season.sim_playoff_play(0, 0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_playoff_play(&mut self, conference: usize, round: usize, matchup: usize, rng: &mut impl Rng) -> Result<Option<Game>, String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate playoff play: Regular season is not complete"));
        }

        // Ensure the playoffs have started
        let bracket = self.playoffs.conference_bracket(conference)
            .ok_or_else(|| format!("Cannot simulate playoff play: Conference bracket {} not found", conference))?;
        if bracket.is_empty() {
            return Err(String::from("Cannot simulate playoff play: Playoffs have not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match bracket.get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous playoff round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate playoff round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the playoff round
        let playoff_round = match self.playoffs.conference_bracket_mut(conference)
            .and_then(|b| b.get_mut(round)) {
            Some(r) => r,
            None => return Err(format!("No such playoff round: {}", round))
        };

        // Get the matchup
        let playoff_matchup = match playoff_round.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup {} in playoff round {}", matchup, round))
        };

        // Ensure the matchup is not already complete
        if playoff_matchup.context().game_over() {
            return Err(format!("Playoff round {} matchup {} is already complete", round, matchup));
        }

        // Get the home and away teams
        let home_id = *playoff_matchup.home_team();
        let away_id = *playoff_matchup.away_team();

        let home_team = match self.teams.get(&home_id) {
            Some(t) => t,
            None => return Err(format!("Playoff matchup references nonexistent home team ID: {}", home_id))
        };
        let away_team = match self.teams.get(&away_id) {
            Some(t) => t,
            None => return Err(format!("Playoff matchup references nonexistent away team ID: {}", away_id))
        };

        // Create a new game if game has not started, or get existing game
        if playoff_matchup.game().is_none() {
            *playoff_matchup.game_mut() = Some(Game::new());
        }

        // Simulate the next play
        let simulator = GameSimulator::new();
        let context = match simulator.sim_play(
            home_team, away_team,
            playoff_matchup.context().clone(),
            playoff_matchup.game_mut().as_mut().unwrap(),
            rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating playoff play: {}", e))
        };

        // If game is over, archive game stats, clear game, update context
        if context.game_over() {
            *playoff_matchup.home_stats_mut() = Some(
                playoff_matchup.game().as_ref().ok_or(
                    "Failed to archive home stats for playoff game"
                )?.home_stats()
            );
            *playoff_matchup.away_stats_mut() = Some(
                playoff_matchup.game().as_ref().ok_or(
                    "Failed to archive away stats for playoff game"
                )?.away_stats()
            );
            *playoff_matchup.context_mut() = context;
            return Ok(playoff_matchup.take_game());
        }
        *playoff_matchup.context_mut() = context;
        Ok(None)
    }

    /// Simulate all matchups in a specific conference bracket round
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate the first round of conference bracket 0
    /// let res = my_league_season.sim_playoff_conference_round(0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_playoff_conference_round(&mut self, conference: usize, round: usize, rng: &mut impl Rng) -> Result<(), String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate playoff round: Regular season is not complete"));
        }

        // Ensure the bracket exists
        let bracket = self.playoffs.conference_bracket(conference)
            .ok_or_else(|| format!("Cannot simulate playoff round: Conference bracket {} not found", conference))?;
        if bracket.is_empty() {
            return Err(String::from("Cannot simulate playoff round: Playoffs have not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match bracket.get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous playoff round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate playoff round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the number of matchups in this round
        let num_matchups = match bracket.get(round) {
            Some(r) => r.matchups().len(),
            None => return Err(format!("No such playoff round: {}", round))
        };

        // Simulate each matchup in the round
        for i in 0..num_matchups {
            // Skip matchups that have already been completed
            let is_complete = match self.playoffs.conference_bracket(conference)
                .and_then(|b| b.get(round)) {
                Some(r) => match r.matchups().get(i) {
                    Some(m) => m.context().game_over(),
                    None => continue
                },
                None => continue
            };
            if is_complete {
                continue;
            }

            // Simulate the matchup
            self.sim_playoff_matchup(conference, round, i, rng)?;
        }
        Ok(())
    }

    /// Simulate a winners bracket round
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::conference::{LeagueConference, LeagueDivision};
    ///
    /// // Create a new season with 2 conferences
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add teams
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Create conference structure
    /// let mut afc = LeagueConference::with_name("AFC");
    /// let mut afc_div = LeagueDivision::with_name("East");
    /// afc_div.add_team(0);
    /// afc_div.add_team(1);
    /// afc.add_division(afc_div);
    /// my_league_season.add_conference(afc);
    ///
    /// let mut nfc = LeagueConference::with_name("NFC");
    /// let mut nfc_div = LeagueDivision::with_name("East");
    /// nfc_div.add_team(2);
    /// nfc_div.add_team(3);
    /// nfc.add_division(nfc_div);
    /// my_league_season.add_conference(nfc);
    ///
    /// // Generate schedule and simulate regular season
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate conference playoffs and simulate all conference brackets
    /// let mut options = LeagueSeasonPlayoffOptions::new();
    /// options.use_conference_brackets = true;
    /// options.playoff_teams_per_conference = 2;
    /// options.division_winners_guaranteed = true;
    /// my_league_season.set_playoff_options(options).unwrap();
    /// let _ = my_league_season.generate_playoffs(&mut rng);
    /// let _ = my_league_season.sim_playoff_round(0, &mut rng);
    ///
    /// // Generate the winners bracket
    /// let _ = my_league_season.generate_next_playoff_round(&mut rng);
    ///
    /// // Simulate the first winners bracket round
    /// let res = my_league_season.sim_winners_bracket_round(0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_winners_bracket_round(&mut self, round: usize, rng: &mut impl Rng) -> Result<(), String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate winners bracket round: Regular season is not complete"));
        }

        // Ensure this is a conference playoff
        if !self.playoffs.is_conference_playoff() {
            return Err(String::from("Cannot simulate winners bracket: Not a conference playoff"));
        }

        // Ensure the winners bracket has started
        if self.playoffs.winners_bracket().is_empty() {
            return Err(String::from("Cannot simulate winners bracket round: Winners bracket has not been generated"));
        }

        // Check if the prior round is complete (if not the first round)
        if round > 0 {
            let prev_round = match self.playoffs.winners_bracket().get(round - 1) {
                Some(r) => r,
                None => return Err(format!("Failed to get previous winners bracket round {}", round - 1))
            };
            if !prev_round.complete() {
                return Err(format!(
                    "Cannot simulate winners bracket round {}: Previous round {} is not complete",
                    round, round - 1
                ));
            }
        }

        // Get the number of matchups in this round
        let num_matchups = match self.playoffs.winners_bracket().get(round) {
            Some(r) => r.matchups().len(),
            None => return Err(format!("No such winners bracket round: {}", round))
        };

        // Simulate each matchup in the round
        for i in 0..num_matchups {
            // Skip matchups that have already been completed
            let is_complete = match self.playoffs.winners_bracket().get(round) {
                Some(r) => match r.matchups().get(i) {
                    Some(m) => m.context().game_over(),
                    None => continue
                },
                None => continue
            };
            if is_complete {
                continue;
            }

            // Simulate the matchup
            self.sim_winners_bracket_matchup(round, i, rng)?;
        }
        Ok(())
    }

    /// Simulate a full playoff round across all conference brackets
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate the first playoff round
    /// let res = my_league_season.sim_playoff_round(0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_playoff_round(&mut self, round: usize, rng: &mut impl Rng) -> Result<(), String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate playoff round: Regular season is not complete"));
        }

        // Ensure the playoffs have started
        if self.playoffs.conference_brackets().is_empty() {
            return Err(String::from("Cannot simulate playoff round: Playoffs have not been generated"));
        }

        // Simulate the round in each conference bracket
        let conference_ids: Vec<usize> = self.playoffs.conference_brackets().keys().copied().collect();
        for conf_id in conference_ids {
            // Skip conferences that don't have this round
            let has_round = self.playoffs.conference_bracket(conf_id)
                .is_some_and(|b| b.len() > round);
            if !has_round {
                continue;
            }

            // Skip conferences whose round is already complete
            let round_complete = self.playoffs.conference_bracket(conf_id)
                .and_then(|b| b.get(round))
                .is_some_and(|r| r.complete());
            if round_complete {
                continue;
            }

            self.sim_playoff_conference_round(conf_id, round, rng)?;
        }
        Ok(())
    }

    /// Simulate all remaining playoffs
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire regular season
    /// my_league_season.sim_regular_season(&mut rng);
    ///
    /// // Generate playoffs with 4 teams
    /// let mut playoff_options = LeagueSeasonPlayoffOptions::new();
    /// playoff_options.num_playoff_teams = 4;
    /// my_league_season.set_playoff_options(playoff_options).unwrap();
    /// my_league_season.generate_playoffs(&mut rng);
    ///
    /// // Simulate all playoffs
    /// let res = my_league_season.sim_playoffs(&mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_playoffs(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        // Ensure the regular season is complete
        if !self.regular_season_complete() {
            return Err(String::from("Cannot simulate playoffs: regular season is not complete"));
        }

        // Ensure the playoffs have started
        if self.playoffs.conference_brackets().is_empty() {
            return Err(String::from("Cannot simulate playoffs: playoffs have not been generated"));
        }

        // Simulate rounds until playoffs are complete
        while !self.playoffs.complete() {
            // If conference brackets are not yet complete, simulate them
            if !self.playoffs.conference_brackets_complete() {
                // Get the current round index (minimum across all brackets)
                let current_round = self.playoffs
                    .conference_brackets().values().map(|b| b.len().saturating_sub(1))
                    .min()
                    .unwrap_or_default();

                // Simulate the current round across all conferences
                self.sim_playoff_round(current_round, rng)?;

                // Generate the next round if needed and playoffs aren't done
                if !self.playoffs.complete() {
                    self.generate_next_playoff_round(rng)?;
                }
            } else if self.playoffs.is_conference_playoff() {
                // Conference brackets complete, simulate winners bracket
                let current_round = self.playoffs.winners_bracket().len().saturating_sub(1);

                self.sim_winners_bracket_round(current_round, rng)?;

                // Generate the next winners bracket round if needed
                if !self.playoffs.complete() {
                    self.generate_next_playoff_round(rng)?;
                }
            }
        }
        Ok(())
    }

    /// Simulate the next play of a season matchup
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first game of the first week
    /// let res = my_league_season.sim_play(0, 0, &mut rng);
    /// assert!(res.is_ok());
    /// ```
    pub fn sim_play(&mut self, week: usize, matchup: usize, rng: &mut impl Rng) -> Result<Option<Game>, String> {
        // Check if the prior week is not complete
        if week > 0 {
            let prev_week = match self.weeks.get(week - 1) {
                Some(w) => w,
                None => return Err(format!("Failed to get previous week {} from season {}", week-1, self.year))
            };
            if !prev_week.complete() {
                return Err(
                    format!(
                        "Cannot simulate week {} for season {}: previous week {} not complete",
                        week, self.year, week-1
                    )
                );
            }
        }

        // Try to get the given week
        let mut _week_to_sim = match self.weeks.get_mut(week) {
            Some(w) => w,
            None => return Err(format!("No such week for season {}: {}", self.year, week)),
        };

        // Try to get the given matchup
        let mut _matchup_to_sim = match _week_to_sim.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup in season {} week {}: {}", self.year, week, matchup)),
        };

        // Ensure the matchup is not already complete
        if _matchup_to_sim.context().game_over() {
            return Err(format!("Season {} week {} matchup {} is already complete", self.year, week, matchup));
        }

        // Try to get the home team for the matchup
        let home_id = _matchup_to_sim.home_team();
        let home_team = match self.teams.get(home_id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "Season {} week {} matchup {} references nonexistent home team ID: {}",
                    self.year, week, matchup, home_id
                )
            )
        };

        // Try to get the away team for the matchup
        let away_id = _matchup_to_sim.away_team();
        let away_team = match self.teams.get(away_id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "Season {} week {} matchup {} references nonexistent away team ID: {}",
                    self.year, week, matchup, away_id
                )
            )
        };

        // Create a new game if game has not started, or get existing game
        if _matchup_to_sim.game().is_none() {
            *_matchup_to_sim.game_mut() = Some(Game::new());
        }

        // Simulate the next play
        let simulator = GameSimulator::new();
        let context = match simulator.sim_play(
            home_team, away_team,
            _matchup_to_sim.context().clone(),
            _matchup_to_sim.game_mut().as_mut().unwrap(),
            rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating matchup: {}", e))
        };

        // If game is over, archive game stats, clear game, update context
        if context.game_over() {
            *_matchup_to_sim.home_stats_mut() = Some(
                _matchup_to_sim.game().as_ref().ok_or(
                    "Failed to archive home stats for game"
                )?.home_stats()
            );
            *_matchup_to_sim.away_stats_mut() = Some(
                _matchup_to_sim.game().as_ref().ok_or(
                    "Failed to archive away stats for game"
                )?.away_stats()
            );
            *_matchup_to_sim.context_mut() = context;
            return Ok(_matchup_to_sim.take_game());
        }
        *_matchup_to_sim.context_mut() = context;
        Ok(None)
    }

    /// Simulate a season matchup
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first game of the first week
    /// my_league_season.sim_matchup(0, 0, &mut rng);
    /// ```
    pub fn sim_matchup(&mut self, week: usize, matchup: usize, rng: &mut impl Rng) -> Result<Game, String> {
        // Check if the prior week is not complete
        if week > 0 {
            let prev_week = match self.weeks.get(week - 1) {
                Some(w) => w,
                None => return Err(format!("Failed to get previous week {} from season {}", week-1, self.year))
            };
            if !prev_week.complete() {
                return Err(
                    format!(
                        "Cannot simulate week {} for season {}: previous week {} not complete",
                        week, self.year, week-1
                    )
                );
            }
        }
        
        // Try to get the given week
        let mut _week_to_sim = match self.weeks.get_mut(week) {
            Some(w) => w,
            None => return Err(format!("No such week for season {}: {}", self.year, week)),
        };

        // Try to get the given matchup
        let mut _matchup_to_sim = match _week_to_sim.matchups_mut().get_mut(matchup) {
            Some(m) => m,
            None => return Err(format!("No such matchup in season {} week {}: {}", self.year, week, matchup)),
        };

        // Ensure the matchup is not already complete
        if _matchup_to_sim.context().game_over() {
            return Err(format!("Season {} week {} matchup {} is already complete", self.year, week, matchup));
        }

        // Try to get the home team for the matchup
        let home_id = _matchup_to_sim.home_team();
        let home_team = match self.teams.get(home_id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "Season {} week {} matchup {} references nonexistent home team ID: {}",
                    self.year, week, matchup, home_id
                )
            )
        };

        // Try to get the away team for the matchup
        let away_id = _matchup_to_sim.away_team();
        let away_team = match self.teams.get(away_id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "Season {} week {} matchup {} references nonexistent away team ID: {}",
                    self.year, week, matchup, away_id
                )
            )
        };

        // Simulate the matchup
        let mut game = Game::new();
        let simulator = GameSimulator::new();
        let context = match simulator.sim_game(
            home_team, away_team,
            _matchup_to_sim.context().clone(),
            &mut game, rng
        ) {
            Ok(c) => c,
            Err(e) => return Err(format!("Error while simulating matchup: {}", e))
        };

        // Archive the game stats, clear the game, update the context
        *_matchup_to_sim.home_stats_mut() = Some(game.home_stats());
        *_matchup_to_sim.away_stats_mut() = Some(game.away_stats());
        *_matchup_to_sim.context_mut() = context;
        Ok(game)
    }

    /// Simulate a full week of season matchups
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first week of the season
    /// my_league_season.sim_week(0, &mut rng);
    /// ```
    pub fn sim_week(&mut self, week: usize, rng: &mut impl Rng) -> Result<(), String> {
        // Check if the prior week is not complete
        if week > 0 {
            let prev_week = match self.weeks.get(week - 1) {
                Some(w) => w,
                None => return Err(format!("Failed to get previous week {} from season {}", week-1, self.year))
            };
            if !prev_week.complete() {
                return Err(
                    format!(
                        "Cannot simulate week {} for season {}: previous week {} not complete",
                        week, self.year, week-1
                    )
                );
            }
        }

        // Try to get the given week
        let mut _week_to_sim = match self.weeks.get_mut(week) {
            Some(w) => w,
            None => return Err(format!("No such week for season {}: {}", self.year, week)),
        };

        // Check if the current week is complete
        if _week_to_sim.complete() {
            return Err(format!("Season {} week {} already completed", self.year, week));
        }

        // Loop through the week's matchups mutably
        for (i, matchup) in _week_to_sim.matchups_mut().iter_mut().enumerate() {
            // Skip matchups that have already been completed
            if matchup.context().game_over() {
                continue
            }

            // Try to get the home team for the matchup
            let home_id = matchup.home_team();
            let home_team = match self.teams.get(home_id) {
                Some(t) => t,
                None => return Err(
                    format!(
                        "Season {} week {} matchup {} references nonexistent home team ID: {}",
                        self.year, week, i, home_id
                    )
                )
            };

            // Try to get the away team for the matchup
            let away_id = matchup.away_team();
            let away_team = match self.teams.get(away_id) {
                Some(t) => t,
                None => return Err(
                    format!(
                        "Season {} week {} matchup {} references nonexistent away team ID: {}",
                        self.year, week, i, away_id
                    )
                )
            };

            // Simulate the matchup
            let mut game = Game::new();
            let simulator = GameSimulator::new();
            let context = match simulator.sim_game(
                home_team, away_team,
                matchup.context().clone(),
                &mut game, rng
            ) {
                Ok(c) => c,
                Err(e) => return Err(format!("Error while simulating matchup: {}", e))
            };

            // Update the matchup context and stats
            *matchup.context_mut() = context;
            *matchup.away_stats_mut() = Some(game.away_stats());
            *matchup.home_stats_mut() = Some(game.home_stats());
        }
        Ok(())
    }

    /// Simulate the regular season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire season
    /// my_league_season.sim_regular_season(&mut rng);
    /// ```
    pub fn sim_regular_season(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        for i in 0..self.weeks.len() {
            // Skip weeks which have already completed
            let week = match self.weeks.get(i) {
                Some(w) => w,
                None => return Err(
                    format!(
                        "Failed to simulate season {} week {}: No such week",
                        self.year, i
                    )
                ),
            };
            if week.complete() {
                continue;
            }

            // Simulate the week
            match self.sim_week(i, rng) {
                Ok(()) => (),
                Err(error) => return Err(
                    format!(
                        "Failed to simulate season {} week {}: {}",
                        self.year,
                        i, error
                    )
                ),
            }
        }
        Ok(())
    }

    /// Simulate a full season of matchups
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire season
    /// my_league_season.sim(&mut rng);
    /// ```
    pub fn sim(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        for i in 0..self.weeks.len() {
            // Skip weeks which have already completed
            let week = match self.weeks.get(i) {
                Some(w) => w,
                None => return Err(
                    format!(
                        "Failed to simulate season {} week {}: {}",
                        self.year, i, "No such week"
                    )
                ),
            };
            if week.complete() {
                continue;
            }

            // Simulate the week
            match self.sim_week(i, rng) {
                Ok(()) => (),
                Err(error) => return Err(
                    format!(
                        "Failed to simulate season {} week {}: {}",
                        self.year,
                        i, error
                    )
                ),
            }
        }
        Ok(())
    }

    /// Get all season matchups involving a team
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::matchup::LeagueSeasonMatchups;
    ///
    /// // Create a new season
    /// let mut my_league_season = LeagueSeason::new();
    ///
    /// // Add 4 teams to the season
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the entire season
    /// my_league_season.sim(&mut rng);
    ///
    /// // Get the mathups for team 0
    /// let matchups: LeagueSeasonMatchups = my_league_season.team_matchups(0).unwrap();
    /// ```
    pub fn team_matchups(&self, id: usize) -> Result<LeagueSeasonMatchups, String> {
        // Ensure the given team ID exists
        let _team = match self.team(id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "No team found with ID {} in season {}",
                    id, self.year()
                )
            )
        };

        // Construct the matchups vector
        let mut matchups: Vec<Option<LeagueSeasonMatchup>> = Vec::new();
        for week in self.weeks.iter() {
            matchups.push(week.team_matchup(id));
        }
        Ok(LeagueSeasonMatchups::new(id, matchups))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// A season of 8 teams, with two conferences of the given sizes (each one
    /// division), the first named "North" and the second unnamed
    fn season_with_conferences(north: usize, other: usize) -> LeagueSeason {
        let mut season = LeagueSeason::new();
        for id in 0..(north + other) {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        let mut north_conf = LeagueConference::with_name("North");
        let mut north_div = LeagueDivision::with_name("East");
        for id in 0..north {
            north_div.add_team(id).unwrap();
        }
        north_conf.add_division(north_div).unwrap();
        season.add_conference(north_conf).unwrap();

        let mut other_conf = LeagueConference::new();
        let mut other_div = LeagueDivision::new();
        for id in north..(north + other) {
            other_div.add_team(id).unwrap();
        }
        other_conf.add_division(other_div).unwrap();
        season.add_conference(other_conf).unwrap();
        season
    }

    #[test]
    fn test_assign_team() {
        // North: 0 and 1 in one division; the other: 2 and 3
        let mut season = season_with_conferences(2, 2);
        season.conferences_mut()[1].add_division(LeagueDivision::new()).unwrap();
        season.add_team(4, FootballTeam::new()).unwrap();

        // Move team 0 across conferences, and place team 4, in no division
        season.assign_team(0, 1, 0).unwrap();
        season.assign_team(4, 1, 1).unwrap();
        assert!(!season.conferences()[0].contains_team(0));
        assert_eq!(season.conferences()[1].division(0).unwrap().teams(), &vec![2, 3, 0]);
        assert_eq!(season.conferences()[1].division(1).unwrap().teams(), &vec![4]);

        // Placing a team where it is keeps its order
        season.assign_team(2, 1, 0).unwrap();
        assert_eq!(season.conferences()[1].division(0).unwrap().teams(), &vec![2, 3, 0]);

        // Unknown teams and places are refused, and nothing moves
        assert_eq!(season.assign_team(9, 0, 0), Err(String::from("No season team with ID: 9")));
        assert_eq!(season.assign_team(1, 2, 0), Err(String::from("No conference with index 2")));
        assert_eq!(
            season.assign_team(1, 0, 1),
            Err(String::from("No division with index 1 in conference 0"))
        );
        assert!(season.conferences()[0].contains_team(1));

        // Once the schedule is generated, teams stay put
        let mut season = season_with_conferences(2, 2);
        let mut rng = StdRng::seed_from_u64(1);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        let year = *season.year();
        assert_eq!(
            season.assign_team(1, 1, 0),
            Err(format!("Cannot place team 1 for season {}: schedule already generated", year))
        );
    }

    fn season_of(num_teams: usize) -> LeagueSeason {
        let mut season = LeagueSeason::new();
        for id in 0..num_teams {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        season
    }

    fn weeks(weeks: usize) -> LeagueSeasonScheduleOptions {
        LeagueSeasonScheduleOptions { weeks: Some(weeks), ..LeagueSeasonScheduleOptions::new() }
    }

    #[test]
    fn test_check_schedule_options_round_robin() {
        let defaults = LeagueSeasonScheduleOptions::new();
        assert_eq!(
            season_of(3).check_schedule_options(&defaults),
            Err(String::from("Less than 4 teams, not enough teams to generate a schedule: 3"))
        );
        assert_eq!(
            season_of(5).check_schedule_options(&defaults),
            Err(String::from("Odd number of teams, cannot generate a schedule: 5"))
        );

        // 4 teams: 3 to 9 weeks, 6 by default, a shift of at most the weeks
        let season = season_of(4);
        assert_eq!(season.check_schedule_options(&defaults), Ok(()));
        assert_eq!(season.check_schedule_options(&weeks(3)), Ok(()));
        assert_eq!(season.check_schedule_options(&weeks(9)), Ok(()));
        assert_eq!(
            season.check_schedule_options(&weeks(2)),
            Err(String::from(
                "Schedule must involve teams playing each other team at least 1 time (3 games): 2 given"
            ))
        );
        assert_eq!(
            season.check_schedule_options(&weeks(10)),
            Err(String::from(
                "Schedule can involve teams playing each other team at most 3 times (9 games): 10 given"
            ))
        );
        let shifted = LeagueSeasonScheduleOptions { shift: Some(7), ..LeagueSeasonScheduleOptions::new() };
        assert_eq!(
            season.check_schedule_options(&shifted),
            Err(String::from("Shift (7) must be less than the number of weeks (6)"))
        );
    }

    #[test]
    fn test_check_schedule_options_structured() {
        // A structured schedule ignores the weeks
        let mut season = season_with_conferences(2, 2);
        assert_eq!(season.check_schedule_options(&weeks(100)), Ok(()));

        // Its divisions must be of equal size in each conference
        season.conferences_mut()[1].add_division(LeagueDivision::new()).unwrap();
        assert_eq!(
            season.check_schedule_options(&LeagueSeasonScheduleOptions::new()),
            Err(String::from("Conference '' has divisions of unequal size: [2, 0]"))
        );
    }

    #[test]
    fn test_generate_schedule_refusal_leaves_season_unchanged() {
        // Refused before the default conference is created
        let mut season = season_of(3);
        let mut rng = StdRng::seed_from_u64(1);
        assert!(season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).is_err());
        assert!(season.conferences().is_empty());
        assert!(season.weeks().is_empty());

        // Once the season has started, options that pass the check are
        // still refused
        let mut season = season_of(4);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_week(0, &mut rng).unwrap();
        let options = LeagueSeasonScheduleOptions::new();
        assert_eq!(season.check_schedule_options(&options), Ok(()));
        assert_eq!(
            season.generate_schedule(options, &mut rng),
            Err(String::from("Season has already started, cannot re-generate schedule"))
        );
    }

    /// Each bracket's games, as (home, away), round by round
    fn bracket_games(playoffs: &LeagueSeasonPlayoffs) -> Vec<Vec<Vec<(usize, usize)>>> {
        playoffs
            .conference_brackets()
            .values()
            .chain(std::iter::once(playoffs.winners_bracket()))
            .map(|rounds| {
                rounds
                    .iter()
                    .map(|week| week.matchups().iter().map(|m| (*m.home_team(), *m.away_team())).collect())
                    .collect()
            })
            .collect()
    }

    /// The preview has the seeds and first round `generate_playoffs` then
    /// creates, and the season is left unchanged
    fn assert_preview_matches(mut season: LeagueSeason, options: LeagueSeasonPlayoffOptions) {
        let preview = season.preview_playoffs(&options).unwrap();
        assert_eq!(season.playoffs(), &LeagueSeasonPlayoffs::new());

        season.set_playoff_options(options).unwrap();
        season.generate_playoffs(&mut StdRng::seed_from_u64(99)).unwrap();
        let playoffs = season.playoffs();
        assert_eq!(preview.num_teams(), playoffs.num_teams());
        for id in 0..season.teams().len() {
            assert_eq!(preview.team_in_playoffs(id), playoffs.team_in_playoffs(id), "team {}", id);
            assert_eq!(preview.team_seed(id).ok(), playoffs.team_seed(id).ok(), "team {}", id);
            assert_eq!(preview.team_conference(id).ok(), playoffs.team_conference(id).ok(), "team {}", id);
        }
        assert_eq!(bracket_games(&preview), bracket_games(playoffs));
    }

    #[test]
    fn test_preview_playoffs_single_bracket() {
        let mut rng = StdRng::seed_from_u64(4);
        let mut season = season_of(6);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Refused as generate_playoffs refuses, before the regular season ends
        let mut options = LeagueSeasonPlayoffOptions::new();
        options.num_playoff_teams = 6;
        assert_eq!(
            season.preview_playoffs(&options),
            Err(String::from("Cannot generate playoffs: Regular season is not complete"))
        );

        season.sim_regular_season(&mut rng).unwrap();
        let mut too_many = options.clone();
        too_many.num_playoff_teams = 7;
        assert_eq!(
            season.preview_playoffs(&too_many).err(),
            season.clone().set_playoff_options(too_many).err()
        );
        assert_preview_matches(season, options);
    }

    #[test]
    fn test_preview_playoffs_conference_brackets() {
        let mut rng = StdRng::seed_from_u64(6);
        let mut season = season_with_conferences(3, 3);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();
        assert_preview_matches(season, conference_options(3));
    }

    #[test]
    fn test_conference_names() {
        // North is named, the other conference is not
        let mut season = season_with_conferences(2, 2);

        // A name in use is refused, on adding and on renaming
        assert_eq!(
            season.add_conference(LeagueConference::with_name("North")),
            Err(String::from("Conference name 'North' is already in use"))
        );
        assert_eq!(
            season.rename_conference(1, "North"),
            Err(String::from("Conference name 'North' is already in use"))
        );

        // A conference keeps its own name, several may be unnamed, and names
        // are at most 64 characters
        assert_eq!(season.rename_conference(0, "North"), Ok(()));
        assert_eq!(season.add_conference(LeagueConference::new()), Ok(()));
        assert_eq!(season.rename_conference(1, "South"), Ok(()));
        assert_eq!(season.conferences()[1].name(), "South");
        assert!(season.rename_conference(1, &"x".repeat(65)).is_err());
        assert_eq!(season.rename_conference(5, "East"), Err(String::from("No conference with index 5")));
    }

    #[test]
    fn test_edit_divisions() {
        // North's one division holds teams 0 and 1
        let mut season = season_with_conferences(2, 2);
        assert_eq!(season.add_division(0, "West"), Ok(1));
        assert_eq!(season.add_division(0, "Central"), Ok(2));
        assert_eq!(season.rename_division(0, 1, "Pacific"), Ok(()));
        let names = |season: &LeagueSeason| -> Vec<String> {
            season.conferences()[0].divisions().iter().map(|d| d.name().to_string()).collect()
        };
        assert_eq!(names(&season), vec!["East", "Pacific", "Central"]);

        // Only an empty division can be removed; the later ones move up
        assert_eq!(
            season.remove_division(0, 0),
            Err(String::from("Cannot remove division 0 from conference 0: it still has 2 teams"))
        );
        assert_eq!(season.remove_division(0, 1), Ok(()));
        assert_eq!(names(&season), vec!["East", "Central"]);
        assert_eq!(
            season.rename_division(0, 2, "West"),
            Err(String::from("No division with index 2 in conference 0"))
        );
        assert!(season.add_division(0, &"x".repeat(65)).is_err());
        season.remove_division(0, 1).unwrap();

        // Once the schedule is generated, the conferences stay as they are
        let mut rng = StdRng::seed_from_u64(1);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        assert_eq!(
            season.rename_conference(0, "South"),
            Err(String::from("Cannot rename conference 0: Schedule already generated"))
        );
        assert_eq!(
            season.add_division(0, "West"),
            Err(String::from("Cannot add division to conference 0: Schedule already generated"))
        );
        assert_eq!(
            season.rename_division(0, 0, "West"),
            Err(String::from("Cannot rename division 0 in conference 0: Schedule already generated"))
        );
        assert_eq!(
            season.remove_division(0, 0),
            Err(String::from("Cannot remove division 0 from conference 0: Schedule already generated"))
        );
    }

    #[test]
    fn test_season_settings_and_champion() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut season = season_of(4);
        assert_eq!(season.schedule_options(), None);
        assert_eq!(season.playoff_options(), None);

        // The playoff format can be chosen ahead of time, within the checks
        let mut early = LeagueSeasonPlayoffOptions::new();
        early.num_playoff_teams = 2;
        assert_eq!(season.set_playoff_options(early.clone()), Ok(()));
        assert_eq!(season.playoff_options(), Some(&early));
        let mut too_many = early.clone();
        too_many.num_playoff_teams = 5;
        assert_eq!(season.set_playoff_options(too_many.clone()), season.check_playoff_options(&too_many));
        assert_eq!(season.playoff_options(), Some(&early));

        // Generating uses the options set, and refuses without them
        let mut schedule = LeagueSeasonScheduleOptions::new();
        schedule.shift = Some(1);
        season.generate_schedule(schedule.clone(), &mut rng).unwrap();
        assert_eq!(season.schedule_options(), Some(&schedule));
        season.sim_regular_season(&mut rng).unwrap();
        let mut playoffs = LeagueSeasonPlayoffOptions::new();
        playoffs.num_playoff_teams = 4;
        season.set_playoff_options(playoffs.clone()).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        assert_eq!(season.playoff_options(), Some(&playoffs));

        // Setting the same options keeps the bracket; other options clear it
        // until it is generated again, until a playoff game is played
        let bracket = season.playoffs().clone();
        season.set_playoff_options(playoffs.clone()).unwrap();
        assert_eq!(season.playoffs(), &bracket);
        season.set_playoff_options(early.clone()).unwrap();
        assert_eq!(season.playoffs(), &LeagueSeasonPlayoffs::new());
        season.set_playoff_options(playoffs.clone()).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        season.sim_playoff_round(0, &mut rng).unwrap();
        assert_eq!(
            season.set_playoff_options(early),
            Err(format!("Cannot set the playoff options for season {}: playoffs already started", season.year()))
        );

        // The champion is known once the final is played
        assert_eq!(season.champion(), None);
        season.sim_playoffs(&mut rng).unwrap();
        let champion = season.champion().unwrap();
        assert_eq!(season.team_won_championship(champion), Ok(true));

        // The settings are saved with the season, and a season saved without
        // them still loads
        let saved = serde_json::to_value(&season).unwrap();
        let loaded: LeagueSeason = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(loaded, season);
        let mut old = saved;
        for key in ["schedule_options", "playoff_options"] {
            old.as_object_mut().unwrap().remove(key);
        }
        let loaded: LeagueSeason = serde_json::from_value(old).unwrap();
        assert_eq!((loaded.schedule_options(), loaded.playoff_options()), (None, None));
        assert_eq!(loaded.weeks(), season.weeks());
    }

    #[test]
    fn test_schedule_refuses_a_team_in_no_division() {
        let mut season = season_with_conferences(2, 2);
        season.add_team(4, FootballTeam::new()).unwrap();
        let refusal = Err(format!("Team 4 ({}) is not in any division", FootballTeam::new().name()));
        assert_eq!(season.check_schedule_options(&LeagueSeasonScheduleOptions::new()), refusal);
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng), refusal);
        assert!(season.weeks().is_empty());

        // Without conferences every team is scheduled, in the default one
        let season = season_of(4);
        assert_eq!(season.check_schedule_options(&LeagueSeasonScheduleOptions::new()), Ok(()));
    }

    fn conference_options(per_conference: usize) -> LeagueSeasonPlayoffOptions {
        let mut options = LeagueSeasonPlayoffOptions::new();
        options.use_conference_brackets = true;
        options.playoff_teams_per_conference = per_conference;
        options
    }

    /// A team's playoff status as (round, eliminated, champion)
    fn playoff_status(season: &LeagueSeason, team_id: usize) -> (usize, bool, bool) {
        let status = season.team_playoff_status(team_id).unwrap();
        (status.round(), status.eliminated(), status.champion())
    }

    /// The teams of a playoff round's games, as (winner, loser) once played
    fn round_results(round: &LeagueSeasonWeek) -> Vec<(usize, usize)> {
        round
            .matchups()
            .iter()
            .map(|m| {
                let winner = m.winner().unwrap();
                let loser = if winner == *m.home_team() { *m.away_team() } else { *m.home_team() };
                (winner, loser)
            })
            .collect()
    }

    fn round_teams(round: &LeagueSeasonWeek) -> Vec<usize> {
        round.matchups().iter().flat_map(|m| [*m.home_team(), *m.away_team()]).collect()
    }

    /// Every team but the champion lost in the round its status names, the
    /// rounds counted over its conference bracket and then the winners bracket
    fn assert_final_statuses(season: &LeagueSeason, conference_rounds: usize) {
        let playoffs = season.playoffs();
        let champion = playoffs.champion().unwrap();
        assert_eq!(playoff_status(season, champion), (playoffs.num_rounds() - 1, false, true));
        for team_id in (0..season.teams().len()).filter(|id| playoffs.team_in_playoffs(*id) && *id != champion) {
            let (round, eliminated, champion) = playoff_status(season, team_id);
            assert!(eliminated && !champion, "team {}", team_id);
            let week = if round < conference_rounds {
                let conference = playoffs.team_conference(team_id).unwrap();
                &playoffs.conference_bracket(conference).unwrap()[round]
            } else {
                &playoffs.winners_bracket()[round - conference_rounds]
            };
            assert!(
                round_results(week).iter().any(|(_, loser)| *loser == team_id),
                "team {} did not lose in round {}",
                team_id,
                round
            );
        }
    }

    #[test]
    fn test_team_playoff_status_single_bracket() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut season = LeagueSeason::new();
        for id in 0..6 {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();
        assert!(season.team_playoff_status(0).is_err());
        assert!(season.team_playoff_status(6).is_err());

        // Six teams: a wild card round of four, the top two seeds waiting
        let mut options = LeagueSeasonPlayoffOptions::new();
        options.num_playoff_teams = 6;
        season.set_playoff_options(options).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        assert_eq!(season.playoffs().num_rounds(), 3);
        let wild_card = season.playoffs().conference_bracket(0).unwrap()[0].clone();
        assert_eq!(round_teams(&wild_card).len(), 4);
        for id in 0..6 {
            let round = if round_teams(&wild_card).contains(&id) { 0 } else { 1 };
            assert_eq!(playoff_status(&season, id), (round, false, false), "team {}", id);
        }

        // The wild card losers are out in round 0, its winners wait for round
        // 1 before and after it is generated
        season.sim_playoff_round(0, &mut rng).unwrap();
        let results = round_results(&season.playoffs().conference_bracket(0).unwrap()[0]);
        for _ in 0..2 {
            for (winner, loser) in results.iter() {
                assert_eq!(playoff_status(&season, *winner), (1, false, false));
                assert_eq!(playoff_status(&season, *loser), (0, true, false));
            }
            if season.playoffs().conference_bracket(0).unwrap().len() == 1 {
                season.generate_next_playoff_round(&mut rng).unwrap();
            }
        }

        season.sim_playoffs(&mut rng).unwrap();
        assert_final_statuses(&season, 3);
    }

    #[test]
    fn test_team_playoff_status_winners_bracket_bye() {
        // Three conferences of two teams: each plays its final, then the
        // winners bracket has a wild card game and a bye before its final
        let mut rng = StdRng::seed_from_u64(3);
        let mut season = LeagueSeason::new();
        for id in 0..6 {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        for first in [0, 2, 4] {
            let mut conference = LeagueConference::new();
            let mut division = LeagueDivision::new();
            division.add_team(first).unwrap();
            division.add_team(first + 1).unwrap();
            conference.add_division(division).unwrap();
            season.add_conference(conference).unwrap();
        }
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();
        season.set_playoff_options(conference_options(2)).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        assert_eq!(season.playoffs().num_rounds(), 3);

        // The conference champions wait for the winners bracket's wild card
        // round until it is generated; then the one left out waits for the final
        season.sim_playoff_round(0, &mut rng).unwrap();
        let champions: Vec<usize> = (0..3)
            .map(|c| season.playoffs().conference_champion(c).unwrap())
            .collect();
        for champion in champions.iter() {
            assert_eq!(playoff_status(&season, *champion), (1, false, false));
        }
        season.generate_next_playoff_round(&mut rng).unwrap();
        let wild_card = round_teams(&season.playoffs().winners_bracket()[0]);
        assert_eq!(wild_card.len(), 2);
        for champion in champions.iter() {
            let round = if wild_card.contains(champion) { 1 } else { 2 };
            assert_eq!(playoff_status(&season, *champion), (round, false, false));
        }

        season.sim_playoffs(&mut rng).unwrap();
        assert_final_statuses(&season, 1);
    }

    #[test]
    fn test_team_playoff_status_conference_brackets() {
        let mut rng = StdRng::seed_from_u64(11);
        let mut season = season_with_conferences(3, 3);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();

        // Each conference: a wild card game, then its final; then the
        // championship between the conference champions
        season.set_playoff_options(conference_options(3)).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        assert_eq!(season.playoffs().num_rounds(), 3);
        for conference in 0..2 {
            for (id, team) in season.playoffs().conference_teams(conference) {
                let round = if team.seed() == 1 { 1 } else { 0 };
                assert_eq!(playoff_status(&season, id), (round, false, false), "team {}", id);
            }
        }

        // With the conference brackets done, their champions wait for the
        // championship, before and after it is generated
        season.sim_playoff_round(0, &mut rng).unwrap();
        season.generate_next_playoff_round(&mut rng).unwrap();
        season.sim_playoff_round(1, &mut rng).unwrap();
        let champions: Vec<usize> = (0..2)
            .map(|c| season.playoffs().conference_champion(c).unwrap())
            .collect();
        for _ in 0..2 {
            for champion in champions.iter() {
                assert_eq!(playoff_status(&season, *champion), (2, false, false));
            }
            if season.playoffs().winners_bracket().is_empty() {
                season.generate_next_playoff_round(&mut rng).unwrap();
            }
        }

        season.sim_playoffs(&mut rng).unwrap();
        assert_final_statuses(&season, 2);
        let runner_up = champions.iter().find(|id| Some(**id) != season.playoffs().champion()).unwrap();
        assert_eq!(playoff_status(&season, *runner_up), (2, true, false));
    }

    #[test]
    fn test_check_playoff_options_single_bracket() {
        let season = season_with_conferences(4, 4);
        let mut options = LeagueSeasonPlayoffOptions::new();

        options.num_playoff_teams = 1;
        assert_eq!(
            season.check_playoff_options(&options),
            Err(String::from("Playoffs must have at least 2 teams, got 1"))
        );
        options.num_playoff_teams = 9;
        assert_eq!(
            season.check_playoff_options(&options),
            Err(String::from("Cannot have more playoff teams (9) than season teams (8)"))
        );
        options.num_playoff_teams = 8;
        assert_eq!(season.check_playoff_options(&options), Ok(()));
    }

    #[test]
    fn test_check_playoff_options_conference_brackets() {
        let season = season_with_conferences(4, 4);

        // The bracket builder needs 2 teams per conference, so the check does
        assert_eq!(
            season.check_playoff_options(&conference_options(1)),
            Err(String::from("Playoffs must have at least 2 teams per conference, got 1"))
        );
        assert_eq!(season.check_playoff_options(&conference_options(4)), Ok(()));

        // The per-conference count, not the single-bracket count, applies
        let mut options = conference_options(2);
        options.num_playoff_teams = 100;
        assert_eq!(season.check_playoff_options(&options), Ok(()));

        // A conference is named, or numbered from 1 if it has no name
        let season = season_with_conferences(5, 5);
        assert_eq!(
            season.check_playoff_options(&conference_options(6)),
            Err(String::from("Cannot have 6 playoff teams in conference North which only has 5 teams"))
        );
        let mut season = season_with_conferences(5, 5);
        *season.conferences_mut()[0].name_mut() = String::new();
        assert_eq!(
            season.check_playoff_options(&conference_options(6)),
            Err(String::from("Cannot have 6 playoff teams in conference 1 which only has 5 teams"))
        );

        let season = season_with_conferences(5, 3);
        assert_eq!(
            season.check_playoff_options(&conference_options(2)),
            Err(String::from("Conferences have unequal number of teams: [5, 3]"))
        );
    }

    #[test]
    fn test_check_playoff_options_one_conference_uses_single_bracket() {
        let mut season = LeagueSeason::new();
        for id in 0..4 {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        let mut conference = LeagueConference::with_name("Only");
        let mut division = LeagueDivision::with_name("Only");
        for id in 0..4 {
            division.add_team(id).unwrap();
        }
        conference.add_division(division).unwrap();
        season.add_conference(conference).unwrap();

        // Conference brackets are ignored, so the per-conference count is too
        let mut options = conference_options(1);
        options.num_playoff_teams = 4;
        assert_eq!(season.check_playoff_options(&options), Ok(()));
        options.num_playoff_teams = 5;
        assert!(season.check_playoff_options(&options).is_err());
    }

    #[test]
    fn test_generate_playoffs_refusal_leaves_season_unchanged() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut season = season_with_conferences(4, 4);
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();

        // 1 per conference used to pass the first check, add the teams, then
        // fail in the bracket builder, leaving teams and no rounds; now it is
        // refused when set, and nothing is generated without options
        let res = season.set_playoff_options(conference_options(1));
        assert_eq!(res, Err(String::from("Playoffs must have at least 2 teams per conference, got 1")));
        assert_eq!(season.playoff_options(), None);
        assert_eq!(
            season.generate_playoffs(&mut rng),
            Err(format!("Cannot generate playoffs: No playoff options set for season {}", season.year()))
        );
        assert_eq!(season.playoffs(), &LeagueSeasonPlayoffs::new());

        // Valid options still generate afterwards
        season.set_playoff_options(conference_options(2)).unwrap();
        assert!(season.generate_playoffs(&mut rng).is_ok());
        assert_ne!(season.playoffs(), &LeagueSeasonPlayoffs::new());
    }

    #[test]
    fn test_playoff_options_read_with_keys_left_out() {
        let options: LeagueSeasonPlayoffOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(options, LeagueSeasonPlayoffOptions::default());

        let options: LeagueSeasonPlayoffOptions =
            serde_json::from_str(r#"{ "num_playoff_teams": 4 }"#).unwrap();
        let expected = LeagueSeasonPlayoffOptions {
            num_playoff_teams: 4,
            ..LeagueSeasonPlayoffOptions::default()
        };
        assert_eq!(options, expected);
    }

    #[test]
    fn test_schedule_options_read_with_keys_left_out() {
        // Every option may be left out; a left-out option reads as unset
        let options: LeagueSeasonScheduleOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(options, LeagueSeasonScheduleOptions::new());

        let options: LeagueSeasonScheduleOptions =
            serde_json::from_str(r#"{ "division_games": 2, "permute": true }"#).unwrap();
        assert_eq!(options.division_games, Some(2));
        assert_eq!(options.permute, Some(true));
        assert_eq!(options.weeks, None);

        // An unset option is still written, as null
        let json = serde_json::to_value(&options).unwrap();
        assert!(json["weeks"].is_null());
        assert!(json.as_object().unwrap().contains_key("weeks"));
    }

    #[test]
    fn test_schedule_gen() {
        // Create a new season
        let mut my_league_season = LeagueSeason::new();
    
        // Add some teams to the season
        let _ = my_league_season.add_team(0, FootballTeam::new());
        let _ = my_league_season.add_team(1, FootballTeam::new());
        let _ = my_league_season.add_team(2, FootballTeam::new());
        let _ = my_league_season.add_team(3, FootballTeam::new());
        let _ = my_league_season.add_team(4, FootballTeam::new());
        let _ = my_league_season.add_team(5, FootballTeam::new());
        
        // Generate the season schedule
        let mut rng = rand::thread_rng();
        let _ = my_league_season.generate_schedule(
            LeagueSeasonScheduleOptions::new(),
            &mut rng
        );

        // Validate the schedule
        // Map team IDs to a tuple of usizes which represent:
        // Home games, away games, consecutive away games
        let mut home_away: BTreeMap<usize, (usize, usize, usize)> = BTreeMap::new();
        for id in my_league_season.teams().keys() {
            home_away.insert(*id, (0, 0, 0));
        }
        for week in my_league_season.weeks() {
            // Loop through the week's matchups
            for matchup in week.matchups().iter() {
                let home_id = matchup.home_team();
                let away_id = matchup.away_team();

                // Tally home games, away games, consecutive away games
                home_away.entry(*home_id)
                    .and_modify(|(home, _, cons_away)| {
                        *home += 1;
                        *cons_away = 0;
                    });
                home_away.entry(*away_id)
                    .and_modify(|(_, away, cons_away)| {
                        *away += 1;
                        *cons_away = 0;
                    });

                // Assert that no team plays three away games in a row
                if let Some(entry) = home_away.get(away_id) {
                    let (_, _, cons_away) = entry;
                    assert!(*cons_away < 3);
                }
            }
        }

        // Assert that each team plays an equal number of home and away games
        for (home, away, _) in home_away.values() {
            assert!(home == away);
        }
    }
}
