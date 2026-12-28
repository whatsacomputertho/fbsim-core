#![doc = include_str!("../../../../docs/league/season/playoffs/picture.md")]
use std::collections::BTreeMap;

#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars;
#[cfg(feature = "rocket_okapi")]
use rocket_okapi::okapi::schemars::JsonSchema;
use serde::{Serialize, Deserialize};

use crate::league::matchup::LeagueTeamRecord;
use crate::league::season::{LeagueSeason, LeagueSeasonPlayoffOptions};

/// # `PlayoffStatus` enum
///
/// Represents a team's playoff qualification status during an ongoing season
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Default, Serialize, Deserialize)]
pub enum PlayoffStatus {
    /// Team has clinched the #1 seed
    ClinchedTopSeed,
    /// Team has clinched its division, and with it a playoff berth
    ClinchedDivision { current_seed: usize },
    /// Team has clinched a playoff berth (with current seed)
    ClinchedPlayoffs { current_seed: usize },
    /// Team is currently in playoff position but hasn't clinched
    InPlayoffPosition { current_seed: usize },
    /// Team is not in playoff position but still mathematically alive
    #[default] InTheHunt,
    /// Team cannot make playoffs regardless of remaining outcomes
    Eliminated,
}

/// # `PlayoffPictureEntry` struct
///
/// Represents a single team's entry in the playoff picture
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct PlayoffPictureEntry {
    team_id: usize,
    team_name: String,
    current_record: LeagueTeamRecord,
    status: PlayoffStatus,
    games_back: f64,
    remaining_games: usize,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    magic_number: Option<usize>,
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    conference: Option<usize>,
}

impl PlayoffPictureEntry {
    /// Initialize a new PlayoffPictureEntry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// ```
    pub fn new() -> PlayoffPictureEntry {
        PlayoffPictureEntry::default()
    }

    /// Get the entry's team ID
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(my_playoff_picture_entry.team_id() == 0);
    /// ```
    pub fn team_id(&self) -> usize {
        self.team_id
    }

    /// Get the entry's team name
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(my_playoff_picture_entry.team_name() == "".to_string());
    /// ```
    pub fn team_name(&self) -> &str {
        &self.team_name
    }

    /// Get the current record of the team in the entry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::matchup::LeagueTeamRecord;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(*my_playoff_picture_entry.current_record() == LeagueTeamRecord::new());
    /// ```
    pub fn current_record(&self) -> &LeagueTeamRecord {
        &self.current_record
    }

    /// Get the playoff status of the team in the entry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::{PlayoffPictureEntry, PlayoffStatus};
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(*my_playoff_picture_entry.status() == PlayoffStatus::InTheHunt);
    /// ```
    pub fn status(&self) -> &PlayoffStatus {
        &self.status
    }

    /// Get games back from the playoff cutoff for the team in the entry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    /// 
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(my_playoff_picture_entry.games_back() == 0.0);
    /// ```
    pub fn games_back(&self) -> f64 {
        self.games_back
    }

    /// Get remaining games in the season for the team in the entry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    /// 
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(my_playoff_picture_entry.remaining_games() == 0);
    /// ```
    pub fn remaining_games(&self) -> usize {
        self.remaining_games
    }

    /// Get the magic number (wins needed to clinch), if applicable
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    /// 
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// let magic_number = my_playoff_picture_entry.magic_number();
    /// assert!(magic_number.is_none());
    /// ```
    pub fn magic_number(&self) -> Option<usize> {
        self.magic_number
    }

    /// Get the index of the team's conference in the season's conferences,
    /// if it is in one
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    ///
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(my_playoff_picture_entry.conference().is_none());
    /// ```
    pub fn conference(&self) -> Option<usize> {
        self.conference
    }

    /// Check if the team has clinched a playoff spot
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    /// 
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(!my_playoff_picture_entry.is_clinched());
    /// ```
    pub fn is_clinched(&self) -> bool {
        matches!(
            self.status,
            PlayoffStatus::ClinchedTopSeed
                | PlayoffStatus::ClinchedDivision { .. }
                | PlayoffStatus::ClinchedPlayoffs { .. }
        )
    }

    /// Check if the team has been eliminated
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPictureEntry;
    /// 
    /// let my_playoff_picture_entry = PlayoffPictureEntry::new();
    /// assert!(!my_playoff_picture_entry.is_eliminated());
    /// ```
    pub fn is_eliminated(&self) -> bool {
        matches!(self.status, PlayoffStatus::Eliminated)
    }
}

/// Internal helper struct for tracking potential record ranges
#[derive(Clone, Debug)]
struct RecordBounds {
    team_id: usize,
    current_wins: usize,
    #[allow(dead_code)]
    current_losses: usize,
    #[allow(dead_code)]
    current_ties: usize,
    remaining_games: usize,
    #[allow(dead_code)]
    total_games: usize,
    max_possible_wins: usize,
    max_possible_win_pct: f64,
    min_possible_wins: usize,
    min_possible_win_pct: f64,
}

impl RecordBounds {
    fn from_record(team_id: usize, record: &LeagueTeamRecord, remaining_games: usize, total_games: usize) -> Self {
        let current_wins = *record.wins();
        let current_losses = *record.losses();
        let current_ties = *record.ties();

        let max_possible_wins = current_wins + remaining_games;
        let min_possible_wins = current_wins;

        // Win percentage = (wins + 0.5*ties) / total_games
        let max_possible_win_pct = if total_games > 0 {
            (max_possible_wins as f64 + 0.5 * current_ties as f64) / total_games as f64
        } else {
            0.0
        };
        let min_possible_win_pct = if total_games > 0 {
            (min_possible_wins as f64 + 0.5 * current_ties as f64) / total_games as f64
        } else {
            0.0
        };

        RecordBounds {
            team_id,
            current_wins,
            current_losses,
            current_ties,
            remaining_games,
            total_games,
            max_possible_wins,
            max_possible_win_pct,
            min_possible_wins,
            min_possible_win_pct,
        }
    }
}

/// # `PlayoffPicture` struct
///
/// Represents the complete playoff picture for a season, showing the
/// qualification status of all teams
#[cfg_attr(feature = "rocket_okapi", derive(JsonSchema))]
#[cfg_attr(feature = "wasm", derive(tsify_next::Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlayoffPicture {
    num_playoff_teams: usize,
    entries: Vec<PlayoffPictureEntry>,
    games_remaining_in_season: usize,
    by_conference: bool,
}

impl PlayoffPicture {
    /// Create the playoff picture for the playoffs the given options would
    /// generate
    ///
    /// ### Arguments
    /// * `season` - The league season to analyze
    /// * `options` - The options the playoffs will be generated with
    ///
    /// ### Returns
    /// * `Ok(PlayoffPicture)` - The current playoff picture
    /// * `Err(String)` - If the season hasn't started or the options are invalid
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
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
    /// let picture = PlayoffPicture::from_season(&my_league_season, &options);
    /// assert!(picture.is_ok());
    ///
    /// // More playoff teams than season teams are refused
    /// options.num_playoff_teams = 5;
    /// assert!(PlayoffPicture::from_season(&my_league_season, &options).is_err());
    /// ```
    pub fn from_season(
        season: &LeagueSeason,
        options: &LeagueSeasonPlayoffOptions,
    ) -> Result<Self, String> {
        season.check_playoff_options(options)?;
        if options.use_conference_brackets && season.conferences().len() > 1 {
            Self::conference_playoff_picture(
                season,
                options.playoff_teams_per_conference,
                options.division_winners_guaranteed,
            )
        } else {
            Self::non_conference_playoff_picture(season, options.num_playoff_teams)
        }
    }

    /// The index of a team's conference in the season's conferences
    fn conference_of(season: &LeagueSeason, team_id: usize) -> Option<usize> {
        season.conferences().iter().position(|c| c.contains_team(team_id))
    }

    /// Build a playoff picture using overall league standings (no conference separation)
    fn non_conference_playoff_picture(season: &LeagueSeason, num_playoff_teams: usize) -> Result<Self, String> {
        let total_teams = season.teams().len();

        // Validate parameters
        if num_playoff_teams == 0 {
            return Err("Number of playoff teams must be at least 1".to_string());
        }
        if num_playoff_teams > total_teams {
            return Err(format!(
                "Number of playoff teams ({}) cannot exceed total teams ({})",
                num_playoff_teams, total_teams
            ));
        }
        if season.weeks().is_empty() {
            return Err("Season has no schedule".to_string());
        }

        // Get current standings
        let standings = season.standings();

        // Calculate total games per team (assumes all teams play same number of games)
        let total_games = season.weeks().len();

        // Compute remaining games for each team
        let mut team_remaining_games: BTreeMap<usize, usize> = BTreeMap::new();
        let mut games_remaining_in_season = 0;

        for week in season.weeks().iter() {
            for matchup in week.matchups().iter() {
                if !matchup.context().game_over() {
                    games_remaining_in_season += 1;
                    *team_remaining_games.entry(*matchup.home_team()).or_insert(0) += 1;
                    *team_remaining_games.entry(*matchup.away_team()).or_insert(0) += 1;
                }
            }
        }

        // Compute record bounds for all teams
        let bounds: Vec<RecordBounds> = standings
            .iter()
            .map(|(team_id, record)| {
                let remaining = *team_remaining_games.get(team_id).unwrap_or(&0);
                RecordBounds::from_record(*team_id, record, remaining, total_games)
            })
            .collect();

        // Build entries for each team
        let mut entries = Vec::with_capacity(total_teams);

        for (position, (team_id, record)) in standings.iter().enumerate() {
            let team_name = season
                .teams()
                .get(team_id)
                .map(|t| t.name().to_string())
                .unwrap_or_else(|| format!("Team {}", team_id));

            let remaining = *team_remaining_games.get(team_id).unwrap_or(&0);
            let in_playoff_position = position < num_playoff_teams;

            // Calculate games back
            let games_back = if in_playoff_position {
                0.0
            } else {
                Self::games_back_from(&standings[num_playoff_teams - 1].1, record)
            };

            // Determine status
            let status = Self::compute_status(
                *team_id,
                position,
                &bounds,
                num_playoff_teams,
            );

            // Calculate magic number for teams in contention
            let magic_number = if matches!(status, PlayoffStatus::Eliminated) {
                None
            } else {
                Self::compute_magic_number(*team_id, &bounds, num_playoff_teams)
            };

            entries.push(PlayoffPictureEntry {
                team_id: *team_id,
                team_name,
                current_record: record.clone(),
                status,
                games_back,
                remaining_games: remaining,
                magic_number,
                conference: Self::conference_of(season, *team_id),
            });
        }

        Ok(PlayoffPicture {
            num_playoff_teams,
            entries,
            games_remaining_in_season,
            by_conference: false,
        })
    }

    /// Build a playoff picture organized by conference
    fn conference_playoff_picture(
        season: &LeagueSeason,
        playoff_teams_per_conference: usize,
        division_winners_guaranteed: bool,
    ) -> Result<Self, String> {
        // Validate that we have conferences
        if season.conferences().is_empty() {
            return Err("Season has no conferences defined".to_string());
        }

        if season.weeks().is_empty() {
            return Err("Season has no schedule".to_string());
        }

        if playoff_teams_per_conference == 0 {
            return Err("Number of playoff teams per conference must be at least 1".to_string());
        }

        // Validate that playoff_teams_per_conference does not exceed the
        // smallest conference size
        let min_conference_size = season
            .conferences()
            .iter()
            .map(|c| c.num_teams())
            .min()
            .unwrap_or(0);

        if playoff_teams_per_conference > min_conference_size {
            return Err(format!(
                "Playoff teams per conference ({}) exceeds the smallest conference size ({})",
                playoff_teams_per_conference, min_conference_size
            ));
        }

        let num_conferences = season.conferences().len();
        let total_playoff_teams = playoff_teams_per_conference * num_conferences;

        // Compute remaining games for each team
        let mut team_remaining_games: BTreeMap<usize, usize> = BTreeMap::new();
        let mut games_remaining_in_season = 0;

        for week in season.weeks().iter() {
            for matchup in week.matchups().iter() {
                if !matchup.context().game_over() {
                    games_remaining_in_season += 1;
                    *team_remaining_games.entry(*matchup.home_team()).or_insert(0) += 1;
                    *team_remaining_games.entry(*matchup.away_team()).or_insert(0) += 1;
                }
            }
        }

        let total_games = season.weeks().len();
        let mut all_entries = Vec::new();

        // Process each conference
        for conf_index in 0..num_conferences {
            let conference = season.conferences().get(conf_index)
                .ok_or_else(|| format!("Conference {} not found", conf_index))?;

            // Seed the conference as generate_playoffs would now
            let conf_standings = season.conference_standings(conf_index)?;
            let seeds = season.conference_playoff_seeds(
                conf_index,
                playoff_teams_per_conference,
                division_winners_guaranteed,
            )?;

            // The seeded teams in seed order, then the rest in standings order
            let mut ordered: Vec<&(usize, LeagueTeamRecord)> = seeds
                .iter()
                .filter_map(|id| conf_standings.iter().find(|(t, _)| t == id))
                .collect();
            ordered.extend(conf_standings.iter().filter(|(t, _)| !seeds.contains(t)));
            let cutoff_record = seeds
                .last()
                .and_then(|id| conf_standings.iter().find(|(t, _)| t == id))
                .map(|(_, record)| record);

            // Compute record bounds for conference teams
            let bounds: Vec<RecordBounds> = conf_standings
                .iter()
                .map(|(team_id, record)| {
                    let remaining = *team_remaining_games.get(team_id).unwrap_or(&0);
                    RecordBounds::from_record(*team_id, record, remaining, total_games)
                })
                .collect();

            // The teams of each division, and whether every division winner
            // is sure of a berth
            let divisions: Vec<Vec<usize>> = conference
                .divisions()
                .iter()
                .map(|d| d.teams().clone())
                .filter(|teams| !teams.is_empty())
                .collect();
            let division_berths = division_winners_guaranteed
                && divisions.len() <= playoff_teams_per_conference;

            // Build entries for each team in the conference
            for (position, (team_id, record)) in ordered.into_iter().enumerate() {
                let team_name = season
                    .teams()
                    .get(team_id)
                    .map(|t| t.name().to_string())
                    .unwrap_or_else(|| format!("Team {}", team_id));

                let remaining = *team_remaining_games.get(team_id).unwrap_or(&0);
                let in_playoff_position = seeds.contains(team_id);

                // Calculate games back (within conference)
                let games_back = match cutoff_record {
                    Some(cutoff) if !in_playoff_position => Self::games_back_from(cutoff, record),
                    _ => 0.0,
                };

                // Determine status (within conference context)
                let status = if division_winners_guaranteed {
                    Self::compute_status_with_division_winners(
                        *team_id,
                        position,
                        in_playoff_position,
                        &bounds,
                        &divisions,
                        division_berths,
                        playoff_teams_per_conference,
                    )
                } else {
                    Self::compute_status(
                        *team_id,
                        position,
                        &bounds,
                        playoff_teams_per_conference,
                    )
                };

                // Calculate magic number
                let magic_number = if matches!(status, PlayoffStatus::Eliminated) {
                    None
                } else {
                    Self::compute_magic_number(*team_id, &bounds, playoff_teams_per_conference)
                };

                all_entries.push(PlayoffPictureEntry {
                    team_id: *team_id,
                    team_name,
                    current_record: record.clone(),
                    status,
                    games_back,
                    remaining_games: remaining,
                    magic_number,
                    conference: Some(conf_index),
                });
            }
        }

        Ok(PlayoffPicture {
            num_playoff_teams: total_playoff_teams,
            entries: all_entries,
            games_remaining_in_season,
            by_conference: true,
        })
    }

    /// Compute a team's playoff status when division winners are guaranteed
    /// a berth
    #[allow(clippy::too_many_arguments)]
    fn compute_status_with_division_winners(
        team_id: usize,
        position: usize,
        in_playoff_position: bool,
        bounds: &[RecordBounds],
        divisions: &[Vec<usize>],
        division_berths: bool,
        num_playoff_teams: usize,
    ) -> PlayoffStatus {
        let current_seed = position + 1;

        // Best case: this team wins out, every other team loses out
        let best = Self::scenario_seeds(bounds, divisions, num_playoff_teams, |b| {
            if b.team_id == team_id {
                (b.max_possible_wins, b.max_possible_win_pct)
            } else {
                (b.min_possible_wins, b.min_possible_win_pct)
            }
        });
        if !best.contains(&team_id) {
            return PlayoffStatus::Eliminated;
        }

        if !in_playoff_position {
            return PlayoffStatus::InTheHunt;
        }

        // Clinched the top seed: no team in the conference can pass it
        if position == 0 && Self::has_clinched_top_seed(team_id, bounds) {
            return PlayoffStatus::ClinchedTopSeed;
        }

        // Clinched the division: no team in its division can pass it
        if division_berths {
            let division_bounds: Vec<RecordBounds> = divisions
                .iter()
                .find(|teams| teams.contains(&team_id))
                .map(|teams| {
                    bounds.iter().filter(|b| teams.contains(&b.team_id)).cloned().collect()
                })
                .unwrap_or_default();
            if Self::has_clinched_top_seed(team_id, &division_bounds) {
                return PlayoffStatus::ClinchedDivision { current_seed };
            }
        }

        // Worst case: this team loses out, every other team wins out
        let worst = Self::scenario_seeds(bounds, divisions, num_playoff_teams, |b| {
            if b.team_id == team_id {
                (b.min_possible_wins, b.min_possible_win_pct)
            } else {
                (b.max_possible_wins, b.max_possible_win_pct)
            }
        });
        if worst.contains(&team_id) {
            return PlayoffStatus::ClinchedPlayoffs { current_seed };
        }

        PlayoffStatus::InPlayoffPosition { current_seed }
    }

    /// Seed a conference from hypothetical final records
    fn scenario_seeds(
        bounds: &[RecordBounds],
        divisions: &[Vec<usize>],
        num_playoff_teams: usize,
        finals: impl Fn(&RecordBounds) -> (usize, f64),
    ) -> Vec<usize> {
        // Rank the teams by their hypothetical final records
        let mut ranked: Vec<(usize, usize, f64)> = bounds
            .iter()
            .map(|b| {
                let (wins, pct) = finals(b);
                (b.team_id, wins, pct)
            })
            .collect();
        ranked.sort_by(|a, b| {
            if Self::would_finish_ahead(a.1, a.2, a.0, b.1, b.2, b.0) {
                std::cmp::Ordering::Less
            } else if Self::would_finish_ahead(b.1, b.2, b.0, a.1, a.2, a.0) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        let ranked: Vec<usize> = ranked.into_iter().map(|(id, _, _)| id).collect();

        // Division winners first, in ranked order, then the best of the rest
        let winners: Vec<usize> = divisions
            .iter()
            .filter_map(|teams| ranked.iter().copied().find(|id| teams.contains(id)))
            .collect();
        let mut seeds: Vec<usize> = ranked
            .iter()
            .copied()
            .filter(|id| winners.contains(id))
            .take(num_playoff_teams)
            .collect();
        for id in ranked {
            if seeds.len() >= num_playoff_teams {
                break;
            }
            if !seeds.contains(&id) {
                seeds.push(id);
            }
        }
        seeds
    }

    /// Compute how many games a team is behind the team at the playoff cutoff
    fn games_back_from(cutoff_record: &LeagueTeamRecord, team_record: &LeagueTeamRecord) -> f64 {
        // Games back = (cutoff_wins - team_wins + 0.5*(cutoff_ties - team_ties)) / 2
        // This follows standard "games back" calculation
        let cutoff_win_value = *cutoff_record.wins() as f64 + 0.5 * *cutoff_record.ties() as f64;
        let team_win_value = *team_record.wins() as f64 + 0.5 * *team_record.ties() as f64;
        let cutoff_loss_value = *cutoff_record.losses() as f64 + 0.5 * *cutoff_record.ties() as f64;
        let team_loss_value = *team_record.losses() as f64 + 0.5 * *team_record.ties() as f64;

        ((cutoff_win_value - team_win_value) + (team_loss_value - cutoff_loss_value)) / 2.0
    }

    /// Compute a team's playoff status
    fn compute_status(
        team_id: usize,
        position: usize,
        bounds: &[RecordBounds],
        num_playoff_teams: usize,
    ) -> PlayoffStatus {
        let in_playoff_position = position < num_playoff_teams;
        let current_seed = position + 1;

        // Check if eliminated (best case can't make playoffs)
        if Self::is_eliminated(team_id, bounds, num_playoff_teams) {
            return PlayoffStatus::Eliminated;
        }

        // Check if clinched top seed
        if in_playoff_position && position == 0 && Self::has_clinched_top_seed(team_id, bounds) {
            return PlayoffStatus::ClinchedTopSeed;
        }

        // Check if clinched playoffs
        if Self::has_clinched_playoffs(team_id, bounds, num_playoff_teams) {
            return PlayoffStatus::ClinchedPlayoffs { current_seed };
        }

        // If in playoff position but not clinched
        if in_playoff_position {
            return PlayoffStatus::InPlayoffPosition { current_seed };
        }

        // Not in playoff position but not eliminated
        PlayoffStatus::InTheHunt
    }

    /// Check if a team has clinched a playoff spot
    ///
    /// A team clinches if: even when they lose ALL remaining games AND
    /// all other teams win ALL remaining games, they still finish in top N
    fn has_clinched_playoffs(
        team_id: usize,
        bounds: &[RecordBounds],
        num_playoff_teams: usize,
    ) -> bool {
        let team_bounds = match bounds.iter().find(|b| b.team_id == team_id) {
            Some(b) => b,
            None => return false,
        };

        // Count how many teams could potentially finish ahead of us
        let mut teams_that_could_pass = 0;

        for other_bounds in bounds.iter() {
            if other_bounds.team_id == team_id {
                continue;
            }

            // Can this team pass us in our worst case vs their best case?
            if Self::would_finish_ahead(
                other_bounds.max_possible_wins,
                other_bounds.max_possible_win_pct,
                other_bounds.team_id,
                team_bounds.min_possible_wins,
                team_bounds.min_possible_win_pct,
                team_id,
            ) {
                teams_that_could_pass += 1;
            }
        }

        // If fewer than num_playoff_teams could pass us, we've clinched
        teams_that_could_pass < num_playoff_teams
    }

    /// Check if a team has clinched the #1 seed
    fn has_clinched_top_seed(team_id: usize, bounds: &[RecordBounds]) -> bool {
        let team_bounds = match bounds.iter().find(|b| b.team_id == team_id) {
            Some(b) => b,
            None => return false,
        };

        // In worst case, can any other team pass us?
        for other_bounds in bounds.iter() {
            if other_bounds.team_id == team_id {
                continue;
            }

            if Self::would_finish_ahead(
                other_bounds.max_possible_wins,
                other_bounds.max_possible_win_pct,
                other_bounds.team_id,
                team_bounds.min_possible_wins,
                team_bounds.min_possible_win_pct,
                team_id,
            ) {
                return false; // Someone could pass us
            }
        }
        true
    }

    /// Check if a team has been eliminated from playoff contention
    ///
    /// A team is eliminated if: even when they win ALL remaining games AND
    /// all teams above them lose ALL remaining games, they still can't finish in top N
    fn is_eliminated(
        team_id: usize,
        bounds: &[RecordBounds],
        num_playoff_teams: usize,
    ) -> bool {
        let team_bounds = match bounds.iter().find(|b| b.team_id == team_id) {
            Some(b) => b,
            None => return true,
        };

        // Count how many teams will definitely finish ahead of us
        let mut teams_definitely_ahead = 0;

        for other_bounds in bounds.iter() {
            if other_bounds.team_id == team_id {
                continue;
            }

            // Will this team definitely be ahead even in their worst case vs our best case?
            if Self::would_finish_ahead(
                other_bounds.min_possible_wins,
                other_bounds.min_possible_win_pct,
                other_bounds.team_id,
                team_bounds.max_possible_wins,
                team_bounds.max_possible_win_pct,
                team_id,
            ) {
                teams_definitely_ahead += 1;
            }
        }

        // If num_playoff_teams or more will definitely be ahead, we're eliminated
        teams_definitely_ahead >= num_playoff_teams
    }

    /// Determine if a team would finish ahead of another team given their records
    fn would_finish_ahead(
        team1_wins: usize,
        team1_pct: f64,
        team1_id: usize,
        team2_wins: usize,
        team2_pct: f64,
        team2_id: usize,
    ) -> bool {
        // Primary: win percentage (higher is better)
        if (team1_pct - team2_pct).abs() > 1e-9 {
            return team1_pct > team2_pct;
        }

        // Secondary: total wins (higher is better)
        if team1_wins != team2_wins {
            return team1_wins > team2_wins;
        }

        // Tertiary: team ID (lower is better)
        team1_id < team2_id
    }

    /// Calculate magic number for clinching playoffs, if applicable
    fn compute_magic_number(
        team_id: usize,
        bounds: &[RecordBounds],
        num_playoff_teams: usize,
    ) -> Option<usize> {
        let team_bounds = bounds.iter().find(|b| b.team_id == team_id)?;

        // If no remaining games, magic number is 0 if clinched, None otherwise
        if team_bounds.remaining_games == 0 {
            if Self::has_clinched_playoffs(team_id, bounds, num_playoff_teams) {
                return Some(0);
            } else {
                return None;
            }
        }

        // Find the team that would be at the cutoff (first team out)
        // Sort bounds by best-case scenario to find who could potentially be in the last spot
        let mut sorted_bounds: Vec<&RecordBounds> = bounds.iter().collect();
        sorted_bounds.sort_by(|a, b| {
            // Sort by max possible win pct descending
            b.max_possible_win_pct.partial_cmp(&a.max_possible_win_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.max_possible_wins.cmp(&a.max_possible_wins))
                .then_with(|| a.team_id.cmp(&b.team_id))
        });

        // Magic number = team's current wins + team's remaining games + 1 - cutoff team's max possible wins
        // Simplified: we need our wins to be greater than what the (num_playoff_teams)th best team could achieve

        // Find teams that could potentially block us (excluding ourselves)
        let mut potential_blockers: Vec<&RecordBounds> = bounds
            .iter()
            .filter(|b| b.team_id != team_id)
            .collect();

        // Sort by max potential (best case for them)
        potential_blockers.sort_by(|a, b| {
            b.max_possible_win_pct.partial_cmp(&a.max_possible_win_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.max_possible_wins.cmp(&a.max_possible_wins))
                .then_with(|| a.team_id.cmp(&b.team_id))
        });

        // The magic number is based on eliminating the possibility of being pushed out
        // We need to beat or tie the (num_playoff_teams)th best team's maximum potential
        if potential_blockers.len() < num_playoff_teams {
            // Not enough other teams to fill playoffs, so we're in
            return Some(0);
        }

        // The team at index (num_playoff_teams - 1) is the last team that could take a playoff spot
        // (since we excluded ourselves, this is the team that would push us out if they finish strong)
        let blocker = potential_blockers[num_playoff_teams - 1];

        // To clinch, we need: our_final_wins > blocker's max wins (accounting for tiebreakers)
        // Magic number = blocker's max wins + 1 - our current wins
        // But we also need to cap it at our remaining games
        let target_wins = blocker.max_possible_wins + 1;
        if team_bounds.current_wins >= target_wins {
            Some(0)
        } else {
            let magic = target_wins - team_bounds.current_wins;
            if magic > team_bounds.remaining_games {
                // Can't reach the magic number with remaining games - might still make it via tiebreakers
                // Return remaining games as an approximation
                Some(team_bounds.remaining_games)
            } else {
                Some(magic)
            }
        }
    }

    /// Get the number of playoff spots
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// assert!(picture.num_playoff_teams() == 2);
    /// ```
    pub fn num_playoff_teams(&self) -> usize {
        self.num_playoff_teams
    }

    /// Whether the picture is by conference: its entries list each
    /// conference's teams in turn, and seeds count from 1 in each
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// let mut my_league_season = LeagueSeason::new();
    /// for id in 0..4 {
    ///     my_league_season.add_team(id, FootballTeam::new());
    /// }
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// assert!(!picture.by_conference());
    /// ```
    pub fn by_conference(&self) -> bool {
        self.by_conference
    }

    /// Get all entries sorted by standings
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let entries = picture.entries();
    /// ```
    pub fn entries(&self) -> &Vec<PlayoffPictureEntry> {
        &self.entries
    }

    /// Get total games remaining in the season
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let entries = picture.entries();
    /// ```
    pub fn games_remaining_in_season(&self) -> usize {
        self.games_remaining_in_season
    }

    /// Get all teams currently in playoff position
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let playoff_teams = picture.playoff_teams();
    /// ```
    pub fn playoff_teams(&self) -> Vec<&PlayoffPictureEntry> {
        self.entries
            .iter()
            .filter(|e| matches!(
                e.status,
                PlayoffStatus::ClinchedTopSeed
                    | PlayoffStatus::ClinchedDivision { .. }
                    | PlayoffStatus::ClinchedPlayoffs { .. }
                    | PlayoffStatus::InPlayoffPosition { .. }
            ))
            .collect()
    }

    /// Get all teams that have clinched a playoff spot
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let clinched_teams = picture.clinched_teams();
    /// ```
    pub fn clinched_teams(&self) -> Vec<&PlayoffPictureEntry> {
        self.entries
            .iter()
            .filter(|e| matches!(
                e.status,
                PlayoffStatus::ClinchedTopSeed
                    | PlayoffStatus::ClinchedDivision { .. }
                    | PlayoffStatus::ClinchedPlayoffs { .. }
            ))
            .collect()
    }

    /// Get all teams still in the hunt (not in playoffs but not eliminated)
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let in_the_hunt = picture.in_the_hunt();
    /// ```
    pub fn in_the_hunt(&self) -> Vec<&PlayoffPictureEntry> {
        self.entries
            .iter()
            .filter(|e| matches!(e.status, PlayoffStatus::InTheHunt))
            .collect()
    }

    /// Get all eliminated teams
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let eliminated_teams = picture.eliminated_teams();
    /// ```
    pub fn eliminated_teams(&self) -> Vec<&PlayoffPictureEntry> {
        self.entries
            .iter()
            .filter(|e| matches!(e.status, PlayoffStatus::Eliminated))
            .collect()
    }

    /// Get a specific team's entry
    ///
    /// ### Example
    /// ```
    /// use fbsim_core::team::FootballTeam;
    /// use fbsim_core::league::season::LeagueSeason;
    /// use fbsim_core::league::season::LeagueSeasonScheduleOptions;
    /// use fbsim_core::league::season::LeagueSeasonPlayoffOptions;
    /// use fbsim_core::league::season::playoffs::picture::PlayoffPicture;
    ///
    /// // Create a new season with 4 teams
    /// let mut my_league_season = LeagueSeason::new();
    /// my_league_season.add_team(0, FootballTeam::new());
    /// my_league_season.add_team(1, FootballTeam::new());
    /// my_league_season.add_team(2, FootballTeam::new());
    /// my_league_season.add_team(3, FootballTeam::new());
    ///
    /// // Generate the season schedule
    /// let mut rng = rand::thread_rng();
    /// my_league_season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng);
    ///
    /// // Get the playoff picture for a 2-team playoff
    /// let picture = PlayoffPicture::from_season(&my_league_season, &LeagueSeasonPlayoffOptions::new()).unwrap();
    /// let team_status = picture.team_status(3);
    /// assert!(team_status.is_some());
    /// ```
    pub fn team_status(&self, team_id: usize) -> Option<&PlayoffPictureEntry> {
        self.entries.iter().find(|e| e.team_id == team_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use crate::game::context::GameContextBuilder;
    use crate::league::season::LeagueSeasonScheduleOptions;
    use crate::league::season::conference::{LeagueConference, LeagueDivision};
    use crate::team::FootballTeam;

    /// Two conferences of two divisions of two teams: North (East 0 and 1,
    /// West 2 and 3) and South (East 4 and 5, West 6 and 7), each team
    /// playing every conference rival once
    fn two_conference_season() -> LeagueSeason {
        let mut season = LeagueSeason::new();
        for id in 0..8 {
            season.add_team(id, FootballTeam::new()).unwrap();
        }
        for (name, first) in [("North", 0), ("South", 4)] {
            let mut conference = LeagueConference::with_name(name);
            for (division, offset) in [("East", 0), ("West", 2)] {
                let mut div = LeagueDivision::with_name(division);
                div.add_team(first + offset).unwrap();
                div.add_team(first + offset + 1).unwrap();
                conference.add_division(div).unwrap();
            }
            season.add_conference(conference).unwrap();
        }
        let mut options = LeagueSeasonScheduleOptions::new();
        options.division_games = Some(1);
        options.conference_games = Some(1);
        let mut rng = StdRng::seed_from_u64(1);
        season.generate_schedule(options, &mut rng).unwrap();
        season
    }

    /// Finish every game, the stronger team winning. In each conference
    /// the West's stronger team wins its division with a worse record than
    /// the East's second team: North finishes 0 (3-0), 1 (2-1), 3 (1-2),
    /// 2 (0-3), and South 4, 5, 7, 6 likewise.
    fn finish_season(season: &mut LeagueSeason) {
        let strength = |id: usize| [100, 90, 20, 30, 80, 70, 50, 60][id];
        for week in season.weeks_mut().iter_mut() {
            for matchup in week.matchups_mut().iter_mut() {
                let home_wins = strength(*matchup.home_team()) > strength(*matchup.away_team());
                let (home_score, away_score) = if home_wins { (21, 7) } else { (7, 21) };
                *matchup.context_mut() = GameContextBuilder::new()
                    .quarter(4)
                    .half_seconds(0)
                    .home_score(home_score)
                    .away_score(away_score)
                    .game_over(true)
                    .build()
                    .unwrap();
            }
        }
    }

    fn flat_options(num_playoff_teams: usize) -> LeagueSeasonPlayoffOptions {
        LeagueSeasonPlayoffOptions { num_playoff_teams, ..Default::default() }
    }

    fn conference_options(division_winners_guaranteed: bool) -> LeagueSeasonPlayoffOptions {
        let mut options = LeagueSeasonPlayoffOptions::new();
        options.use_conference_brackets = true;
        options.playoff_teams_per_conference = 2;
        options.division_winners_guaranteed = division_winners_guaranteed;
        options
    }

    fn order_and_statuses(picture: &PlayoffPicture, conference: usize) -> Vec<(usize, PlayoffStatus)> {
        picture
            .entries()
            .iter()
            .filter(|e| e.conference() == Some(conference))
            .map(|e| (e.team_id(), e.status().clone()))
            .collect()
    }

    /// Every seeded team in the picture has the seed the generated bracket
    /// gives it, and no other team is in the bracket
    fn assert_agrees_with_bracket(season: &LeagueSeason, options: &LeagueSeasonPlayoffOptions) {
        let picture = season.playoff_picture(options).unwrap();
        let mut generated = season.clone();
        generated.set_playoff_options(options.clone()).unwrap();
        generated.generate_playoffs(&mut StdRng::seed_from_u64(2)).unwrap();
        let playoffs = generated.playoffs();
        for entry in picture.entries() {
            let seed = match entry.status() {
                PlayoffStatus::ClinchedTopSeed => Some(1),
                PlayoffStatus::ClinchedDivision { current_seed }
                | PlayoffStatus::ClinchedPlayoffs { current_seed }
                | PlayoffStatus::InPlayoffPosition { current_seed } => Some(*current_seed),
                _ => None,
            };
            match seed {
                Some(seed) => {
                    assert_eq!(playoffs.team_seed(entry.team_id()), Ok(seed), "team {}", entry.team_id());
                    // A single bracket files every team under bracket 0
                    if picture.by_conference() {
                        assert_eq!(playoffs.team_conference(entry.team_id()).ok(), entry.conference());
                    }
                }
                None => assert!(!playoffs.team_in_playoffs(entry.team_id()), "team {}", entry.team_id()),
            }
        }
    }

    #[test]
    fn test_picture_with_division_winners_guaranteed() {
        let mut season = two_conference_season();
        finish_season(&mut season);
        let options = conference_options(true);
        let picture = season.playoff_picture(&options).unwrap();
        assert!(picture.by_conference());
        assert_eq!(picture.num_playoff_teams(), 4);

        // The West winner takes the second seed from the East's second team,
        // whose better record no longer counts
        assert_eq!(order_and_statuses(&picture, 0), vec![
            (0, PlayoffStatus::ClinchedTopSeed),
            (3, PlayoffStatus::ClinchedDivision { current_seed: 2 }),
            (1, PlayoffStatus::Eliminated),
            (2, PlayoffStatus::Eliminated),
        ]);
        assert_eq!(order_and_statuses(&picture, 1), vec![
            (4, PlayoffStatus::ClinchedTopSeed),
            (7, PlayoffStatus::ClinchedDivision { current_seed: 2 }),
            (5, PlayoffStatus::Eliminated),
            (6, PlayoffStatus::Eliminated),
        ]);

        // Games back are counted from the last seed
        let east_second = picture.team_status(1).unwrap();
        assert_eq!(east_second.games_back(), -1.0);

        assert_agrees_with_bracket(&season, &options);
    }

    #[test]
    fn test_picture_without_division_winners_guaranteed() {
        let mut season = two_conference_season();
        finish_season(&mut season);
        let options = conference_options(false);
        let picture = season.playoff_picture(&options).unwrap();

        assert_eq!(order_and_statuses(&picture, 0), vec![
            (0, PlayoffStatus::ClinchedTopSeed),
            (1, PlayoffStatus::ClinchedPlayoffs { current_seed: 2 }),
            (3, PlayoffStatus::Eliminated),
            (2, PlayoffStatus::Eliminated),
        ]);
        assert_agrees_with_bracket(&season, &options);
    }

    #[test]
    fn test_picture_with_division_winners_before_any_games() {
        let season = two_conference_season();
        let picture = season.playoff_picture(&conference_options(true)).unwrap();
        for entry in picture.entries() {
            assert!(
                matches!(entry.status(), PlayoffStatus::InPlayoffPosition { .. } | PlayoffStatus::InTheHunt),
                "team {} is {:?} before any games",
                entry.team_id(),
                entry.status()
            );
        }
        assert_eq!(picture.playoff_teams().len(), 4);
    }

    #[test]
    fn test_picture_single_bracket() {
        let mut season = two_conference_season();
        finish_season(&mut season);

        // Without conference brackets the picture is league-wide, as the
        // playoffs would be, though the season has two conferences
        let mut options = LeagueSeasonPlayoffOptions::new();
        options.num_playoff_teams = 4;
        let picture = season.playoff_picture(&options).unwrap();
        assert!(!picture.by_conference());
        assert_eq!(picture.num_playoff_teams(), 4);
        for entry in picture.entries() {
            let expected = if entry.team_id() < 4 { 0 } else { 1 };
            assert_eq!(entry.conference(), Some(expected));
        }
        assert_agrees_with_bracket(&season, &options);

        // The options are checked as generate_playoffs checks them
        options.num_playoff_teams = 9;
        assert_eq!(
            season.playoff_picture(&options).err(),
            Some(String::from("Cannot have more playoff teams (9) than season teams (8)"))
        );
    }

    #[test]
    fn test_playoff_status_ordering() {
        // Ensure enum variants can be compared
        assert!(PlayoffStatus::ClinchedTopSeed < PlayoffStatus::ClinchedPlayoffs { current_seed: 1 });
    }

    #[test]
    fn test_would_finish_ahead_by_pct() {
        // Team with higher win percentage should finish ahead
        assert!(PlayoffPicture::would_finish_ahead(8, 0.8, 1, 6, 0.6, 2));
        assert!(!PlayoffPicture::would_finish_ahead(6, 0.6, 2, 8, 0.8, 1));
    }

    #[test]
    fn test_would_finish_ahead_by_wins_tiebreaker() {
        // Same percentage, more wins should finish ahead
        assert!(PlayoffPicture::would_finish_ahead(8, 0.5, 1, 4, 0.5, 2));
        assert!(!PlayoffPicture::would_finish_ahead(4, 0.5, 2, 8, 0.5, 1));
    }

    #[test]
    fn test_would_finish_ahead_by_team_id_tiebreaker() {
        // Same percentage and wins, lower team ID wins
        assert!(PlayoffPicture::would_finish_ahead(8, 0.5, 1, 8, 0.5, 2));
        assert!(!PlayoffPicture::would_finish_ahead(8, 0.5, 2, 8, 0.5, 1));
    }

    #[test]
    fn test_entry_is_clinched() {
        let entry = PlayoffPictureEntry {
            team_id: 1,
            team_name: "Test".to_string(),
            current_record: LeagueTeamRecord::new(),
            status: PlayoffStatus::ClinchedPlayoffs { current_seed: 1 },
            games_back: 0.0,
            remaining_games: 0,
            magic_number: Some(0),
            conference: None,
        };
        assert!(entry.is_clinched());
        assert!(!entry.is_eliminated());

        let division = PlayoffPictureEntry {
            status: PlayoffStatus::ClinchedDivision { current_seed: 2 },
            ..entry
        };
        assert!(division.is_clinched());
    }

    #[test]
    fn test_entry_is_eliminated() {
        let entry = PlayoffPictureEntry {
            team_id: 1,
            team_name: "Test".to_string(),
            current_record: LeagueTeamRecord::new(),
            status: PlayoffStatus::Eliminated,
            games_back: 5.0,
            remaining_games: 0,
            magic_number: None,
            conference: None,
        };
        assert!(!entry.is_clinched());
        assert!(entry.is_eliminated());
    }

    #[test]
    fn test_playoff_picture_new_season() {
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        // Create a season with 4 teams
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        // Generate the schedule
        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Get playoff picture for 2-team playoffs
        let picture = PlayoffPicture::from_season(&season, &flat_options(2)).unwrap();

        // All teams should have games remaining
        assert!(picture.games_remaining_in_season() > 0);
        assert_eq!(picture.entries().len(), 4);
        assert_eq!(picture.num_playoff_teams(), 2);

        // At the start, no team should be clinched or eliminated
        assert!(picture.clinched_teams().is_empty());
        assert!(picture.eliminated_teams().is_empty());

        // All teams should be either in playoff position or in the hunt
        for entry in picture.entries() {
            assert!(!entry.is_clinched());
            assert!(!entry.is_eliminated());
            assert!(entry.remaining_games() > 0);
        }
    }

    #[test]
    fn test_playoff_picture_partial_season() {
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        // Create a season with 4 teams
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        // Generate the schedule
        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Simulate half the season
        let total_weeks = season.weeks().len();
        for week_idx in 0..(total_weeks / 2) {
            season.sim_week(week_idx, &mut rng).unwrap();
        }

        // Get playoff picture
        let picture = PlayoffPicture::from_season(&season, &flat_options(2)).unwrap();

        // Should have some games remaining
        assert!(picture.games_remaining_in_season() > 0);
        assert_eq!(picture.entries().len(), 4);

        // Verify playoff_teams returns top 2 teams
        let playoff_teams = picture.playoff_teams();
        assert_eq!(playoff_teams.len(), 2);

        // Verify games back is 0 for playoff teams
        for team in playoff_teams {
            assert_eq!(team.games_back(), 0.0);
        }
    }

    #[test]
    fn test_playoff_picture_complete_season() {
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        // Create a season with 4 teams
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        // Generate and complete the schedule
        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();
        season.sim_regular_season(&mut rng).unwrap();

        // Get playoff picture
        let picture = PlayoffPicture::from_season(&season, &flat_options(2)).unwrap();

        // No games remaining
        assert_eq!(picture.games_remaining_in_season(), 0);

        // All remaining games for each team should be 0
        for entry in picture.entries() {
            assert_eq!(entry.remaining_games(), 0);
        }

        // Top 2 should be clinched, bottom 2 should be eliminated
        let clinched = picture.clinched_teams();
        let eliminated = picture.eliminated_teams();
        assert_eq!(clinched.len(), 2);
        assert_eq!(eliminated.len(), 2);
    }

    #[test]
    fn test_playoff_picture_validation_errors() {
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        // Create a season with 4 teams
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        // Generate the schedule
        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Test: num_playoff_teams = 0 should fail
        let result = PlayoffPicture::from_season(&season, &flat_options(0));
        assert!(result.is_err());

        // Test: num_playoff_teams > total teams should fail
        let result = PlayoffPicture::from_season(&season, &flat_options(5));
        assert!(result.is_err());
    }

    #[test]
    fn test_playoff_picture_empty_schedule() {
        use crate::team::FootballTeam;
        use crate::league::season::LeagueSeason;

        // Create a season with teams but no schedule
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();

        // Should fail because no schedule
        let result = PlayoffPicture::from_season(&season, &flat_options(2));
        assert!(result.is_err());
    }

    #[test]
    fn test_playoff_picture_team_status() {
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        // Create a season with 4 teams
        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        // Generate the schedule
        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Get playoff picture
        let picture = PlayoffPicture::from_season(&season, &flat_options(2)).unwrap();

        // Should be able to look up each team
        for id in 0..4 {
            let status = picture.team_status(id);
            assert!(status.is_some());
            assert_eq!(status.unwrap().team_id(), id);
        }

        // Non-existent team should return None
        assert!(picture.team_status(99).is_none());
    }

    #[test]
    fn test_games_back_calculation() {
        // Test the games back calculation directly
        use crate::team::FootballTeam;
        use crate::league::season::{LeagueSeason, LeagueSeasonScheduleOptions};

        let mut season = LeagueSeason::new();
        season.add_team(0, FootballTeam::new()).unwrap();
        season.add_team(1, FootballTeam::new()).unwrap();
        season.add_team(2, FootballTeam::new()).unwrap();
        season.add_team(3, FootballTeam::new()).unwrap();

        let mut rng = rand::thread_rng();
        season.generate_schedule(LeagueSeasonScheduleOptions::new(), &mut rng).unwrap();

        // Simulate most of the season
        let total_weeks = season.weeks().len();
        for week_idx in 0..(total_weeks - 1) {
            season.sim_week(week_idx, &mut rng).unwrap();
        }

        let picture = PlayoffPicture::from_season(&season, &flat_options(2)).unwrap();

        // Teams in playoff position should have games_back = 0
        for entry in picture.playoff_teams() {
            assert_eq!(entry.games_back(), 0.0);
        }

        // Teams in the hunt should have games_back >= 0
        for entry in picture.in_the_hunt() {
            assert!(entry.games_back() >= 0.0);
        }
    }
}
