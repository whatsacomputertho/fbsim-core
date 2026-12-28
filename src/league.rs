#![doc = include_str!("../docs/league.md")]
pub mod matchup;
pub mod season;
pub mod team;

use crate::team::FootballTeam;
use crate::game::play::Game;
use crate::league::matchup::{LeagueMatchups, LeagueTeamRecord};
use crate::league::team::LeagueTeam;
use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions, LeagueTeamSeasonResult};
use crate::league::season::matchup::{LeagueSeasonMatchup, LeagueSeasonMatchups};
use crate::league::season::week::{LeagueSeasonWeek};

use std::collections::BTreeMap;

#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars;
#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars::JsonSchema;
use rand::Rng;
use serde::{Serialize, Deserialize, Deserializer};

/// Maximum allowed length for a league name
const MAX_LEAGUE_NAME_LEN: usize = 64;

/// # `LeagueRaw` struct
///
/// A `LeagueRaw` represents a league that is freshly deserialized from JSON
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize, Deserialize)]
pub struct LeagueRaw {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub teams: BTreeMap<usize, LeagueTeam>,
    pub current_season: Option<LeagueSeason>,
    pub seasons: Vec<LeagueSeason>
}

impl LeagueRaw {
    pub fn validate(&self) -> Result<(), String> {
        // Ensure the name is within the maximum length
        if let Some(name) = &self.name {
            if name.len() > MAX_LEAGUE_NAME_LEN {
                return Err(format!(
                    "League name '{}' exceeds maximum length of {} characters",
                    name, MAX_LEAGUE_NAME_LEN
                ));
            }
        }

        // Ensure the IDs in the current season map to matching league team IDs
        if let Some(season) = &self.current_season {
            for (id, team) in season.teams().iter() {
                if !self.teams.contains_key(id) {
                    return Err(
                        format!(
                            "Season {} contains team {} with nonexistent ID: {}",
                            season.year(), team.name(), id
                        )
                    )
                }
            }
        }

        // Ensure the IDs in all past seasons map to matching league team IDs
        for season in self.seasons.iter() {
            for (id, team) in season.teams().iter() {
                if !self.teams.contains_key(id) {
                    return Err(
                        format!(
                            "Season {} contains team {} with nonexistent ID: {}",
                            season.year(), team.name(), id
                        )
                    )
                }
            }
        }
        Ok(())
    }
}

/// # `League` struct
///
/// A `League` represents a football league. It contains a vector of teams in
/// the league as `LeagueTeam` objects. It also contains the season that is
/// currently in-progress, and it contains a vector of past seasons
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, type_suffix = "Data"))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize)]
pub struct League {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[cfg_attr(feature = "wasm", tsify(type = "Map<number, LeagueTeam>"))]
    teams: BTreeMap<usize, LeagueTeam>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    current_season: Option<LeagueSeason>,
    seasons: Vec<LeagueSeason>
}

impl TryFrom<LeagueRaw> for League {
    type Error = String;

    fn try_from(item: LeagueRaw) -> Result<Self, Self::Error> {
        // Validate the raw league
        match item.validate() {
            Ok(()) => (),
            Err(error) => return Err(error),
        };

        // If valid, then convert
        Ok(
            League{
                name: item.name,
                teams: item.teams,
                current_season: item.current_season,
                seasons: item.seasons
            }
        )
    }
}

impl<'de> Deserialize<'de> for League {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // Only deserialize if the conversion from raw succeeds
        let raw = LeagueRaw::deserialize(deserializer)?;
        League::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl Default for League {
    /// Default constructor for the League struct
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    /// 
    /// let my_league = League::default();
    /// ```
    fn default() -> Self {
        League{
            name: None,
            teams: BTreeMap::new(),
            current_season: None,
            seasons: Vec::new()
        }
    }
}

impl League {
    /// Constructor for the `League` struct in which the vec of league
    /// teams is empty
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let my_league = League::new();
    /// ```
    pub fn new() -> League {
        League::default()
    }

    /// Read a League from JSON text, presumably read from a file
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let text = r#"{ "teams": { "0": { }, "1": { } }, "seasons": [] }"#;
    /// let my_league = League::from_file_text(text).unwrap();
    /// assert_eq!(my_league.teams().len(), 2);
    /// assert!(League::from_file_text("not a league").is_err());
    /// ```
    pub fn from_file_text(text: &str) -> Result<League, String> {
        serde_json::from_str(text).map_err(|e| format!("Invalid league file: {}", e))
    }

    /// Convert the league to a JSON string for writing to a JSON file
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let mut my_league = League::new();
    /// my_league.add_team();
    /// my_league.set_name(Some(String::from("Dynasty League"))).unwrap();
    /// let text = my_league.to_file_text().unwrap();
    /// assert_eq!(League::from_file_text(&text).unwrap(), my_league);
    /// ```
    pub fn to_file_text(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Cannot write league file: {}", e))
    }

    /// Get the name of the league
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let my_league = League::new();
    /// assert_eq!(my_league.name(), None);
    /// ```
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Set the name of the league, or clear it with `None`
    ///
    /// Refused for a name over 64 characters.
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let mut my_league = League::new();
    /// my_league.set_name(Some(String::from("Dynasty League"))).unwrap();
    /// assert_eq!(my_league.name(), Some("Dynasty League"));
    /// assert!(my_league.set_name(Some("x".repeat(65))).is_err());
    /// ```
    pub fn set_name(&mut self, name: Option<String>) -> Result<(), String> {
        if let Some(name) = &name {
            if name.len() > MAX_LEAGUE_NAME_LEN {
                return Err(format!(
                    "League name '{}' exceeds maximum length of {} characters",
                    name, MAX_LEAGUE_NAME_LEN
                ));
            }
        }
        self.name = name;
        Ok(())
    }

    /// Adds a `LeagueTeam` to a `League`
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// let mut my_league = League::new();
    /// my_league.add_team();
    /// ```
    pub fn add_team(&mut self) {
        // Get the last item in the BTreeMap, which is auto-sorted by ID
        if let Some((&max_id, _)) = self.teams.iter().next_back() {
            // The list is non-empty and has a max ID
            self.teams.insert(max_id + 1, LeagueTeam::new());
        } else {
            // The list is empty
            self.teams.insert(0, LeagueTeam::new());
        }
    }

    /// Borrows the BTreeMap of teams immutably
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add a few LeagueTeams to the League
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Get the BTreeMap of LeagueTeams
    /// let my_teams = my_league.teams();
    /// ```
    pub fn teams(&self) -> &BTreeMap<usize, LeagueTeam> {
        &self.teams
    }

    /// Borrows an immutable `LeagueTeam` from a `League` given the team ID
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add a few LeagueTeams to the League
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Get the LeagueTeam with ID 2
    /// let my_team = my_league.team(2);
    /// ```
    pub fn team(&self, id: usize) -> Option<&LeagueTeam> {
        self.teams.get(&id)
    }

    /// Get a league team as it was in the most recent season it played
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    /// use fbsim_core::team::FootballTeam;
    ///
    /// // Create a league with two teams, the first in the current season
    /// let mut my_league = League::new();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_season().unwrap();
    /// let team = FootballTeam::from_overalls("Cobras", "COB", 60, 60).unwrap();
    /// my_league.add_season_team(0, team).unwrap();
    ///
    /// assert_eq!(my_league.latest_team(0).unwrap().name(), "Cobras");
    /// assert!(my_league.latest_team(1).is_none());
    /// ```
    pub fn latest_team(&self, id: usize) -> Option<&FootballTeam> {
        if !self.teams.contains_key(&id) {
            return None;
        }
        self.current_season
            .iter()
            .chain(self.seasons.iter().rev())
            .filter_map(|season| season.teams().get(&id).map(|team| (*season.year(), team)))
            .max_by_key(|(year, _)| *year)
            .map(|(_, team)| team)
    }

    /// Borrows a season from a `League` identified by its year
    ///
    /// ### Example
    /// ```
    /// use std::collections::BTreeMap;
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Create a new season in the league
    /// let _ = my_league.add_season();
    ///
    /// // Borrow the past seasons from the League
    /// let my_season = my_league.season(2026);
    /// ```
    pub fn season(&self, year: usize) -> Option<&LeagueSeason> {
        // If the year corresponds to the current season, return it
        if let Some(season) = self.current_season() {
            if *season.year() == year {
                return Some(season);
            }
        }

        // Otherwise search for it in the past seasons
        self.seasons().iter().find(|&season| *season.year() == year).map(|v| v as _)
    }

    /// Borrow a week from a `League` identified by its year
    ///
    /// ### Example
    /// ```
    /// use std::collections::BTreeMap;
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Create a new season in the league
    /// let _ = my_league.add_season();
    ///
    /// // Borrow the past seasons from the League
    /// let my_week = my_league.week(2026, 0);
    /// ```
    pub fn week(&self, year: usize, week: usize) -> Option<&LeagueSeasonWeek> {
        if let Some(season) = self.season(year) {
            return season.weeks().get(week);
        }
        None
    }

    /// Borrow a matchup from a `League` identified by its year
    ///
    /// ### Example
    /// ```
    /// use std::collections::BTreeMap;
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Create a new season in the league
    /// let _ = my_league.add_season();
    ///
    /// // Borrow the past seasons from the League
    /// let my_matchup = my_league.matchup(2026, 0, 0);
    /// ```
    pub fn matchup(&self, year: usize, week: usize, matchup: usize) -> Option<&LeagueSeasonMatchup> {
        if let Some(week) = self.week(year, week) {
            return week.matchups().get(matchup);
        }
        None
    }

    /// Borrows the past seasons from a `League`
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let my_league = League::new();
    ///
    /// // Borrow the past seasons from the League
    /// let past_seasons = my_league.seasons();
    /// ```
    pub fn seasons(&self) -> &Vec<LeagueSeason> {
        &self.seasons
    }

    /// Borrows the current season from a `League`
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Instantiate a new League
    /// let my_league = League::new();
    ///
    /// // Borrow the current season from the League
    /// let my_season: &Option<LeagueSeason> = my_league.current_season();
    /// ```
    pub fn current_season(&self) -> &Option<LeagueSeason> {
        &self.current_season
    }

    /// Mutably borrows the current season from a `League`
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeason;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Borrow the current season from the League
    /// let my_season = my_league.current_season_mut();
    /// ```
    pub fn current_season_mut(&mut self) -> &mut Option<LeagueSeason> {
        &mut self.current_season
    }

    /// Gets the most recent year among the completed seasons
    fn most_recent_year(&self) -> usize {
        let mut most_recent_year = 0_usize;
        let seasons = self.seasons();
        for season in seasons.iter() {
            let season_year = season.year();
            if *season_year > most_recent_year {
                most_recent_year = *season_year;
            }
        }
        most_recent_year
    }

    /// Creates a new `LeagueSeason` and archives the current `LeagueSeason`
    /// if the current `LeagueSeason` is complete
    ///
    /// ### Example
    /// ```
    /// use std::collections::BTreeMap;
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    /// ```
    pub fn add_season(&mut self) -> Result<(), String> {
        // Check if the current season exists
        if let Some(season) = &mut self.current_season {
            // If so, then check if the season is complete
            if season.complete() {
                // If the season is complete, archive and create new season
                let most_recent_year = season.year();
                let mut new_season = LeagueSeason::new();
                let new_year = new_season.year_mut();
                *new_year = most_recent_year + 1;
                let old_season = season.clone();
                *season = new_season;
                self.seasons.push(old_season);
                return Ok(());
            }

            // If the season is not complete, then error
            return Err(
                format!(
                    "Cannot create new season: {}",
                    "Current season still in progress"
                )
            );
        }

        // Create a new league season
        let mut new_season = LeagueSeason::new();

        // If the past seasons list is empty then stick with the default year
        if self.seasons.is_empty() {
            self.current_season = Some(new_season);
            return Ok(());
        }

        // If the past seasons list is nonempty then update the year
        let most_recent_year = self.most_recent_year();
        let new_year = new_season.year_mut();
        *new_year = most_recent_year + 1;
        self.current_season = Some(new_season);
        Ok(())
    }

    /// Start the next season using the same settings and structure as a
    /// previous season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::{LeagueSeasonPlayoffOptions, LeagueSeasonScheduleOptions};
    ///
    /// // A season of 4 teams, played to the end
    /// let mut rng = rand::thread_rng();
    /// let mut my_league = League::new();
    /// my_league.add_season().unwrap();
    /// for id in 0..4 {
    ///     my_league.add_team();
    ///     my_league.add_season_team(id, FootballTeam::new()).unwrap();
    /// }
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
    /// my_league.sim(&mut rng).unwrap();
    /// let season = my_league.current_season_mut().as_mut().unwrap();
    /// season.set_playoff_options(LeagueSeasonPlayoffOptions::new()).unwrap();
    /// season.generate_playoffs(&mut rng).unwrap();
    /// season.sim_playoffs(&mut rng).unwrap();
    /// let year = *season.year();
    ///
    /// // The next season starts with the same teams
    /// my_league.add_season_from(year).unwrap();
    /// let season = my_league.current_season().as_ref().unwrap();
    /// assert_eq!(*season.year(), year + 1);
    /// assert_eq!(season.teams().len(), 4);
    /// ```
    pub fn add_season_from(&mut self, year: usize) -> Result<(), String> {
        let source = self
            .season(year)
            .ok_or_else(|| format!("No season found with year {}", year))?
            .clone();
        self.add_season()?;
        let new_year = *self
            .current_season
            .as_ref()
            .ok_or("Failed to create the new season")?
            .year();
        self.current_season = Some(source.copy_for_year(new_year));
        Ok(())
    }

    /// Adds a `FootballTeam` to a `LeagueSeason`, and corresponds the
    /// `FootballTeam` to the `LeagueTeam` with the given team ID
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add a new team to the new league
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add a new team to the new season corresponding to the new team
    /// my_league.add_season_team(0, FootballTeam::new());
    /// ```
    pub fn add_season_team(&mut self, id: usize, team: FootballTeam) -> Result<(), String> {
        // Ensure the given team ID exists in the league
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        
        // Add the team to the current season
        // Teams can only be added to the current season since all past seasons
        // must have already completed in order to be archived in that list
        match &mut self.current_season {
            Some(ref mut season) => season.add_team(id, team),
            None => Err("No current season to which to add a new team".to_string()),
        }
    }

    /// Generate a schedule for the current season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    /// ```
    pub fn generate_schedule(&mut self, options: LeagueSeasonScheduleOptions, rng: &mut impl Rng) -> Result<(), String> {
        // Generate a schedule for the current season if it exists
        match &mut self.current_season {
            Some(ref mut season) => season.generate_schedule(options, rng), // Return the result
            None => Err("No current season to simulate".to_string()),
        }
    }

    /// Simulate the entire current season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the season
    /// my_league.sim(&mut rng);
    /// ```
    pub fn sim(&mut self, rng: &mut impl Rng) -> Result<(), String> {
        // Simulate the current season if it exists, return the result
        match &mut self.current_season {
            Some(ref mut season) => season.sim(rng),
            None => Err("No current season to simulate".to_string()),
        }
    }

    /// Simulate a week of the current season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first week of the season
    /// my_league.sim_week(0, &mut rng);
    /// ```
    pub fn sim_week(&mut self, week: usize, rng: &mut impl Rng) -> Result<(), String> {
        // Simulate a week of the current season if it exists, return the result
        match &mut self.current_season {
            Some(ref mut season) => season.sim_week(week, rng),
            None => Err("No current season to simulate".to_string()),
        }
    }

    /// Simulate a matchup from the current season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first week of the season
    /// my_league.sim_matchup(0, 0, &mut rng);
    /// ```
    pub fn sim_matchup(&mut self, week: usize, matchup: usize, rng: &mut impl Rng) -> Result<Game, String> {
        // Simulate a matchup from the current season if it exists, return the result
        match &mut self.current_season {
            Some(ref mut season) => season.sim_matchup(week, matchup, rng),
            None => Err("No current season to simulate".to_string()),
        }
    }

    /// Simulate a play from a matchup in the current season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the first week of the season
    /// my_league.sim_play(0, 0, &mut rng);
    /// ```
    pub fn sim_play(&mut self, week: usize, matchup: usize, rng: &mut impl Rng) -> Result<Option<Game>, String> {
        // Simulate a matchup from the current season if it exists, return the result
        match &mut self.current_season {
            Some(ref mut season) => season.sim_play(week, matchup, rng),
            None => Err("No current season to simulate".to_string()),
        }
    }

    /// Get all matchups involving a team for a given season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::matchup::LeagueSeasonMatchups;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the season
    /// my_league.sim(&mut rng);
    ///
    /// // Get the season matchups for team 0
    /// let matchups: LeagueSeasonMatchups = my_league.team_season_matchups(0, 2026).unwrap();
    /// ```
    pub fn team_season_matchups(&self, id: usize, year: usize) -> Result<LeagueSeasonMatchups, String> {
        // Ensure the team ID exists
        let _team = match self.team(id) {
            Some(t) => t,
            None => return Err(
                format!(
                    "No team found with id {}",
                    id
                )
            )
        };

        // Get the season identified by the given year
        let season = match self.season(year) {
            Some(s) => s,
            None => return Err(
                format!(
                    "No season found with year {}",
                    year
                )
            )
        };

        // Get the matchups involving the given team for that season
        season.team_matchups(id)
    }

    /// Return an iterator over all seasons in which a team participated
    fn seasons_with_team(&self, id: usize) -> impl Iterator<Item = &LeagueSeason> {
        self.current_season
            .iter()
            .chain(self.seasons.iter())
            .filter(move |season| season.team_exists(id))
    }

    /// Get a team's all-time playoff record across all seasons
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::matchup::LeagueTeamRecord;
    ///
    /// // Create a league and add a team
    /// let mut my_league = League::new();
    /// my_league.add_team();
    ///
    /// // Calculate that team's playoff record
    /// let record = my_league.team_playoff_record(0);
    /// assert!(record.is_ok());
    /// assert!(record.unwrap() == LeagueTeamRecord::new());
    /// ```
    pub fn team_playoff_record(&self, id: usize) -> Result<LeagueTeamRecord, String> {
        // Ensure the team ID exists in the league
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        let mut record = LeagueTeamRecord::new();

        // Add the playoff record of each season the team played
        for season in self.seasons_with_team(id) {
            let season_record = season.playoff_record(id)?;
            record.increment_wins(*season_record.wins());
            record.increment_losses(*season_record.losses());
            record.increment_ties(*season_record.ties());
        }
        Ok(record)
    }

    /// Get a team's total championship appearances across all seasons
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// // Create a league and add a team
    /// let mut my_league = League::new();
    /// my_league.add_team();
    ///
    /// // Calculate that team's championship appearances
    /// let appearances = my_league.team_championship_appearances(0);
    /// assert!(appearances.is_ok());
    /// assert!(appearances.unwrap() == 0);
    /// ```
    pub fn team_championship_appearances(&self, id: usize) -> Result<usize, String> {
        // Ensure the team ID exists in the league
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        let mut appearances = 0;

        // Check each season the team played
        for season in self.seasons_with_team(id) {
            if season.team_in_championship(id)? {
                appearances += 1;
            }
        }
        Ok(appearances)
    }

    /// Get a team's total championship wins across all seasons
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::League;
    ///
    /// // Create a league and add a team
    /// let mut my_league = League::new();
    /// my_league.add_team();
    ///
    /// // Calculate that team's championship wins
    /// let wins = my_league.team_championship_wins(0);
    /// assert!(wins.is_ok());
    /// assert!(wins.unwrap() == 0);
    /// ```
    pub fn team_championship_wins(&self, id: usize) -> Result<usize, String> {
        // Ensure the team ID exists in the league
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        let mut wins = 0;

        // Check each season the team played
        for season in self.seasons_with_team(id) {
            if season.team_won_championship(id)? {
                wins += 1;
            }
        }
        Ok(wins)
    }

    /// For a league team, get a vec of its season results
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    ///
    /// let mut my_league = League::new();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_season().unwrap();
    /// my_league.add_season_team(0, FootballTeam::new()).unwrap();
    ///
    /// // Team 0 plays the current season, team 1 has played none
    /// let results = my_league.team_season_results(0).unwrap();
    /// assert_eq!(results.len(), 1);
    /// assert!(my_league.team_season_results(1).unwrap().is_empty());
    /// assert!(my_league.team_season_results(2).is_err());
    /// ```
    pub fn team_season_results(&self, id: usize) -> Result<Vec<LeagueTeamSeasonResult>, String> {
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        let mut results = self
            .seasons_with_team(id)
            .map(|season| season.team_result(id))
            .collect::<Result<Vec<_>, String>>()?;
        results.sort_by_key(|result| std::cmp::Reverse(result.year()));
        Ok(results)
    }

    /// Get all matchups involving a team over all seasons
    ///
    /// ### Example
    /// ```
    /// use std::collections::BTreeMap;
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::League;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    ///
    /// // Instantiate a new League
    /// let mut my_league = League::new();
    ///
    /// // Add 4 new teams to the new league
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    /// my_league.add_team();
    ///
    /// // Create a new season for the new League
    /// let res = my_league.add_season();
    ///
    /// // Add 4 new season teams to the new season
    /// my_league.add_season_team(0, FootballTeam::new());
    /// my_league.add_season_team(1, FootballTeam::new());
    /// my_league.add_season_team(2, FootballTeam::new());
    /// my_league.add_season_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Simulate the season
    /// my_league.sim(&mut rng);
    ///
    /// // Get the season matchups for team 0
    /// let matchups = my_league.team_matchups(0);
    /// assert!(matchups.is_ok());
    /// ```
    pub fn team_matchups(&self, id: usize) -> Result<LeagueMatchups, String> {
        // Ensure the team ID exists in the league
        if !self.teams.contains_key(&id) {
            return Err(format!("No team with ID: {}", id));
        }
        let mut matchups: BTreeMap<usize, LeagueSeasonMatchups> = BTreeMap::new();

        // For the current season, get the team's season matchups
        if let Some(s) = self.current_season() {
            let res = s.team_matchups(id);
            if let Ok(m) = res {
                matchups.insert(*s.year(), m);
            }
        }

        // For each previous season, get the team's season matchups
        for season in self.seasons().iter() {
            let res = season.team_matchups(id);
            if let Ok(m) = res {
                matchups.insert(*season.year(), m);
            }
        }

        // Return the matchups as a LeagueMatchups struct
        Ok(LeagueMatchups::new(matchups))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use crate::league::season::LeagueSeasonPlayoffOptions;
    use crate::league::season::conference::{LeagueConference, LeagueDivision};

    fn team(name: &str) -> FootballTeam {
        FootballTeam::from_overalls(name, "TM", 60, 60).unwrap()
    }

    #[test]
    fn test_latest_team() {
        let mut rng = StdRng::seed_from_u64(1);
        let mut league = League::new();
        for _ in 0..5 {
            league.add_team();
        }

        // The first season: teams 0 to 3, played to the end
        league.add_season().unwrap();
        for id in 0..4 {
            league.add_season_team(id, team(&format!("First {}", id))).unwrap();
        }
        league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        league.sim(&mut rng).unwrap();
        let season = league.current_season_mut().as_mut().unwrap();
        season.set_playoff_options(LeagueSeasonPlayoffOptions::new()).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        season.sim_playoffs(&mut rng).unwrap();

        // The current season: teams 0 and 1 only, team 0 renamed
        league.add_season().unwrap();
        league.add_season_team(0, team("Second 0")).unwrap();
        league.add_season_team(1, team("Second 1")).unwrap();

        // The current season wins for a team in it, the latest past season
        // for one that is not, and a team that never played has none
        assert_eq!(league.latest_team(0).unwrap().name(), "Second 0");
        assert_eq!(league.latest_team(2).unwrap().name(), "First 2");
        assert!(league.latest_team(4).is_none());
        assert!(league.latest_team(9).is_none());
    }

    /// Play the current season to the end
    fn play_season(league: &mut League, rng: &mut StdRng, playoffs: LeagueSeasonPlayoffOptions) {
        league.generate_schedule(LeagueSeasonScheduleOptions::new(), rng).unwrap();
        league.sim(rng).unwrap();
        let season = league.current_season_mut().as_mut().unwrap();
        season.set_playoff_options(playoffs).unwrap();
        season.generate_playoffs(rng).unwrap();
        season.sim_playoffs(rng).unwrap();
    }

    #[test]
    fn test_add_season_from() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut league = League::new();
        league.add_season().unwrap();
        for id in 0..4 {
            league.add_team();
            league.add_season_team(id, team(&format!("Team {}", id))).unwrap();
        }
        let mut conference = LeagueConference::with_name("North");
        let mut division = LeagueDivision::with_name("East");
        for id in 0..4 {
            division.add_team(id).unwrap();
        }
        conference.add_division(division).unwrap();
        league.current_season_mut().as_mut().unwrap().add_conference(conference).unwrap();
        let mut playoffs = LeagueSeasonPlayoffOptions::new();
        playoffs.num_playoff_teams = 2;
        play_season(&mut league, &mut rng, playoffs.clone());
        let first = league.current_season().as_ref().unwrap().clone();
        let year = *first.year();

        // A copy starts with the teams, conferences and playoff format, and
        // nothing played
        assert_eq!(league.add_season_from(1900), Err(String::from("No season found with year 1900")));
        league.add_season_from(year).unwrap();
        let copy = league.current_season().as_ref().unwrap();
        assert_eq!(*copy.year(), year + 1);
        assert_eq!(copy.teams(), first.teams());
        assert_eq!(copy.conferences(), first.conferences());
        assert_eq!(copy.playoff_options(), Some(&playoffs));
        assert_eq!(copy.schedule_options(), None);
        assert!(copy.weeks().is_empty());
        assert!(!copy.playoffs().started());
        assert_eq!(league.seasons().len(), 1);

        // Refused while the current season is in progress, as add_season is
        league.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        assert_eq!(league.add_season_from(year), league.add_season());

        // An archived season can be copied too
        league.sim(&mut rng).unwrap();
        let season = league.current_season_mut().as_mut().unwrap();
        season.set_playoff_options(playoffs).unwrap();
        season.generate_playoffs(&mut rng).unwrap();
        season.sim_playoffs(&mut rng).unwrap();
        league.add_season_from(year).unwrap();
        let copy = league.current_season().as_ref().unwrap();
        assert_eq!(*copy.year(), year + 2);
        assert_eq!(copy.teams(), first.teams());
    }

    #[test]
    fn test_team_season_results() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut league = League::new();
        for _ in 0..5 {
            league.add_team();
        }

        // The first season: teams 0 to 3, a 2-team playoff, played to the end
        league.add_season().unwrap();
        for id in 0..4 {
            league.add_season_team(id, team(&format!("Team {}", id))).unwrap();
        }
        let mut playoffs = LeagueSeasonPlayoffOptions::new();
        playoffs.num_playoff_teams = 2;
        play_season(&mut league, &mut rng, playoffs);
        let first = league.current_season().as_ref().unwrap().clone();

        // The current season: teams 0 and 1, not yet scheduled
        league.add_season().unwrap();
        league.add_season_team(0, team("Team 0")).unwrap();
        league.add_season_team(1, team("Team 1")).unwrap();
        let year = *first.year();

        for id in 0..4 {
            let results = league.team_season_results(id).unwrap();
            let past = results.last().unwrap();

            // Newest first, the current season for the teams in it
            let years: Vec<usize> = results.iter().map(|r| r.year()).collect();
            assert_eq!(years, if id < 2 { vec![year + 1, year] } else { vec![year] }, "team {}", id);
            if id < 2 {
                let current = &results[0];
                assert_eq!(current.record(), &LeagueTeamRecord::new());
                assert!(!current.playoffs_generated());
                assert_eq!(current.playoff_status(), None);
            }

            // The past season agrees with its standings and playoffs
            let standing = first.standings().into_iter().find(|(team, _)| *team == id).unwrap().1;
            assert_eq!(past.record(), &standing, "team {}", id);
            assert_eq!(past.playoff_record(), &first.playoff_record(id).unwrap());
            assert!(past.playoffs_generated());
            assert_eq!(past.playoff_status(), first.team_playoff_status(id).ok().as_ref(), "team {}", id);
            assert_eq!(past.playoff_status().is_some(), first.team_in_playoffs(id).unwrap());
            if first.team_won_championship(id).unwrap() {
                assert!(past.playoff_status().unwrap().champion());
            }
        }

        // A team that never played has no results, and an unknown one errors
        assert!(league.team_season_results(4).unwrap().is_empty());
        assert_eq!(league.team_season_results(9), Err(String::from("No team with ID: 9")));
    }

    #[test]
    fn test_totals_skip_seasons_without_the_team() {
        let mut rng = StdRng::seed_from_u64(9);
        let mut league = League::new();
        for _ in 0..5 {
            league.add_team();
        }

        // The first season: teams 0 to 3, a 2-team playoff, played to the end
        league.add_season().unwrap();
        for id in 0..4 {
            league.add_season_team(id, team(&format!("Team {}", id))).unwrap();
        }
        let mut playoffs = LeagueSeasonPlayoffOptions::new();
        playoffs.num_playoff_teams = 2;
        play_season(&mut league, &mut rng, playoffs);
        let first = league.current_season().as_ref().unwrap().clone();

        // A new season with no teams yet: every total is the first season's
        league.add_season().unwrap();
        for id in 0..4 {
            assert_eq!(league.team_playoff_record(id), first.playoff_record(id), "team {}", id);
            let won = usize::from(first.team_won_championship(id).unwrap());
            let reached = usize::from(first.team_in_championship(id).unwrap());
            assert_eq!(league.team_championship_wins(id), Ok(won), "team {}", id);
            assert_eq!(league.team_championship_appearances(id), Ok(reached), "team {}", id);
        }

        // Team 4 joins now, having sat out the first season; teams 0 to 3
        // sit this one out
        league.add_season_team(4, team("Team 4")).unwrap();
        assert_eq!(league.team_playoff_record(4), Ok(LeagueTeamRecord::new()));
        assert_eq!(league.team_championship_wins(4), Ok(0));
        assert_eq!(league.team_championship_appearances(4), Ok(0));
        assert_eq!(league.team_playoff_record(0), first.playoff_record(0));

        // A team the league does not have still errors
        assert_eq!(league.team_playoff_record(9), Err(String::from("No team with ID: 9")));
        assert_eq!(league.team_championship_wins(9), Err(String::from("No team with ID: 9")));
        assert_eq!(league.team_championship_appearances(9), Err(String::from("No team with ID: 9")));
    }

    #[test]
    fn test_file_text() {
        let mut rng = StdRng::seed_from_u64(8);
        let mut league = League::new();
        for _ in 0..4 {
            league.add_team();
        }

        // A played season and a current one, written and read back whole
        league.add_season().unwrap();
        for id in 0..4 {
            league.add_season_team(id, team(&format!("Team {}", id))).unwrap();
        }
        let mut playoffs = LeagueSeasonPlayoffOptions::new();
        playoffs.num_playoff_teams = 2;
        play_season(&mut league, &mut rng, playoffs);
        league.add_season_from(*league.current_season().as_ref().unwrap().year()).unwrap();
        league.set_name(Some(String::from("Dynasty League"))).unwrap();
        let text = league.to_file_text().unwrap();
        assert_eq!(League::from_file_text(&text).unwrap(), league);

        // The keys are strings in the file; the name is left out when unset
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(file["teams"]["0"].is_object());
        assert_eq!(file["name"], "Dynasty League");
        league.set_name(None).unwrap();
        let text = league.to_file_text().unwrap();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(file.get("name").is_none());
        assert_eq!(League::from_file_text(&text).unwrap().name(), None);

        // A file that is not a league, or breaks its rules (a season team
        // with no league team), is refused
        assert!(League::from_file_text("{").unwrap_err().starts_with("Invalid league file: "));
        file["teams"].as_object_mut().unwrap().remove("3");
        let orphan = serde_json::to_string(&file).unwrap();
        assert!(League::from_file_text(&orphan).unwrap_err().contains("nonexistent ID: 3"));

        // Names are at most 64 characters, when set and in a file
        let long = "x".repeat(65);
        let refusal = format!("League name '{}' exceeds maximum length of 64 characters", long);
        assert_eq!(league.set_name(Some(long.clone())), Err(refusal.clone()));
        assert_eq!(league.name(), None);
        assert_eq!(league.set_name(Some("x".repeat(64))), Ok(()));
        let mut file: serde_json::Value = serde_json::from_str(&league.to_file_text().unwrap()).unwrap();
        file["name"] = serde_json::Value::String(long);
        let text = serde_json::to_string(&file).unwrap();
        assert!(League::from_file_text(&text).unwrap_err().contains(&refusal));
    }
}
