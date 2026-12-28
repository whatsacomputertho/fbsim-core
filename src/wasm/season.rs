//! WASM bridge types for league season management.
//!
//! These types provide JavaScript/TypeScript-compatible wrappers around the
//! core fbsim-core Rust types. They are intended exclusively for JS/TS
//! consumers via WebAssembly and are not part of the public Rust API.
//!
//! Feature-gated behind the `wasm` Cargo feature. Compiled to WebAssembly
//! via `wasm-pack`.

use wasm_bindgen::prelude::*;

use crate::league::matchup::LeagueTeamRecord;
use crate::league::season::matchup::LeagueSeasonMatchups;
use crate::league::season::playoffs::picture::PlayoffPicture;
use crate::league::season::playoffs::{LeagueSeasonPlayoffs, PlayoffTeamStatus};
use crate::game::play::Game as CoreGame;
use crate::game::stat::OffensiveStats;
use crate::league::season::{
    LeagueSeason, LeagueSeasonPlayoffOptions, LeagueSeasonScheduleOptions,
};
use crate::wasm::conference::WasmLeagueConference;
use crate::wasm::rng::WasmRng;
use crate::wasm::team::WasmFootballTeam;

/// A WASM-friendly wrapper around `LeagueSeason`.
#[wasm_bindgen(js_name = "LeagueSeason")]
pub struct WasmLeagueSeason {
    inner: LeagueSeason,
}

#[wasm_bindgen(js_class = "LeagueSeason")]
impl WasmLeagueSeason {
    // ---------------------------------------------------------------
    // Construction & Properties
    // ---------------------------------------------------------------

    /// Creates a new empty season (defaults to the current year).
    #[wasm_bindgen(constructor)]
    pub fn new() -> WasmLeagueSeason {
        WasmLeagueSeason {
            inner: LeagueSeason::new(),
        }
    }

    /// Gets the season year.
    #[wasm_bindgen(getter)]
    pub fn year(&self) -> usize {
        *self.inner.year()
    }

    /// Sets the season year.
    #[wasm_bindgen(setter)]
    pub fn set_year(&mut self, year: usize) {
        *self.inner.year_mut() = year;
    }

    /// Returns true if the season has started (any game played).
    #[wasm_bindgen(getter)]
    pub fn started(&self) -> bool {
        self.inner.started()
    }

    /// Returns true if the regular season is complete.
    #[wasm_bindgen(getter, js_name = "regularSeasonComplete")]
    pub fn regular_season_complete(&self) -> bool {
        self.inner.regular_season_complete()
    }

    /// Returns true if the entire season (including playoffs) is complete.
    #[wasm_bindgen(getter)]
    pub fn complete(&self) -> bool {
        self.inner.complete()
    }

    /// Gets the options used to generate the schedule
    #[wasm_bindgen(getter, js_name = "scheduleOptions")]
    pub fn schedule_options(&self) -> Option<LeagueSeasonScheduleOptions> {
        self.inner.schedule_options().cloned()
    }

    /// Gets the options used to generate the playoffs, or set ahead of time
    #[wasm_bindgen(getter, js_name = "playoffOptions")]
    pub fn playoff_options(&self) -> Option<LeagueSeasonPlayoffOptions> {
        self.inner.playoff_options().cloned()
    }

    /// Sets the playoff options ahead of generating the playoffs
    #[wasm_bindgen(js_name = "setPlayoffOptions")]
    pub fn set_playoff_options(&mut self, options: LeagueSeasonPlayoffOptions) -> Result<(), JsError> {
        self.inner.set_playoff_options(options).map_err(|e| JsError::new(&e))
    }

    /// The team that won the championship; undefined until it is played.
    #[wasm_bindgen(getter)]
    pub fn champion(&self) -> Option<usize> {
        self.inner.champion()
    }

    // ---------------------------------------------------------------
    // Team Management
    // ---------------------------------------------------------------

    /// Adds a team to the season.
    #[wasm_bindgen(js_name = "addTeam")]
    pub fn add_team(&mut self, id: usize, team: &WasmFootballTeam) -> Result<(), JsError> {
        self.inner
            .add_team(id, team.inner().clone())
            .map_err(|e| JsError::new(&e))
    }

    /// Checks if a team exists in the season.
    #[wasm_bindgen(js_name = "teamExists")]
    pub fn team_exists(&self, id: usize) -> bool {
        self.inner.team_exists(id)
    }

    /// Returns the teams as a JS `Map` from team ID to team.
    #[wasm_bindgen(getter, unchecked_return_type = "Map<number, FootballTeamData>")]
    pub fn teams(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.teams())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    // ---------------------------------------------------------------
    // Conference Management
    // ---------------------------------------------------------------

    /// Adds a conference to the season (takes ownership).
    #[wasm_bindgen(js_name = "addConference")]
    pub fn add_conference(
        &mut self,
        conference: WasmLeagueConference,
    ) -> Result<(), JsError> {
        self.inner
            .add_conference(conference.into_inner())
            .map_err(|e| JsError::new(&e))
    }

    /// Returns the conferences as a JSON array.
    #[wasm_bindgen(getter, unchecked_return_type = "LeagueConferenceData[]")]
    pub fn conferences(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.conferences())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    // ---------------------------------------------------------------
    // Schedule Generation
    // ---------------------------------------------------------------

    /// Renames a conference before the schedule is generated
    #[wasm_bindgen(js_name = "renameConference")]
    pub fn rename_conference(&mut self, conference: usize, name: String) -> Result<(), JsError> {
        self.inner.rename_conference(conference, &name).map_err(|e| JsError::new(&e))
    }

    /// Adds a new empty division to a conference before the scheudle
    /// is generated
    #[wasm_bindgen(js_name = "addDivision")]
    pub fn add_division(&mut self, conference: usize, name: String) -> Result<usize, JsError> {
        self.inner.add_division(conference, &name).map_err(|e| JsError::new(&e))
    }

    /// Renames a division in a conference before the schedule is generated
    #[wasm_bindgen(js_name = "renameDivision")]
    pub fn rename_division(&mut self, conference: usize, division: usize, name: String) -> Result<(), JsError> {
        self.inner.rename_division(conference, division, &name).map_err(|e| JsError::new(&e))
    }

    /// Removes a division from a conference before the schedule is generated
    #[wasm_bindgen(js_name = "removeDivision")]
    pub fn remove_division(&mut self, conference: usize, division: usize) -> Result<(), JsError> {
        self.inner.remove_division(conference, division).map_err(|e| JsError::new(&e))
    }

    /// Places a season team in a division and removes it from its previous
    /// division. Errors once the schedule is generated.
    #[wasm_bindgen(js_name = "assignTeam")]
    pub fn assign_team(&mut self, team_id: usize, conference: usize, division: usize) -> Result<(), JsError> {
        self.inner
            .assign_team(team_id, conference, division)
            .map_err(|e| JsError::new(&e))
    }

    /// Validate schedule options against the league size and sructure
    #[wasm_bindgen(js_name = "checkScheduleOptions")]
    pub fn check_schedule_options(&self, options: LeagueSeasonScheduleOptions) -> Option<String> {
        self.inner.check_schedule_options(&options).err()
    }

    /// Generates the regular season schedule.
    ///
    /// `options` is a plain JS object matching `LeagueSeasonScheduleOptions`
    /// (e.g. `{ division_games: 2, permute: true }`).
    #[wasm_bindgen(js_name = "generateSchedule")]
    pub fn generate_schedule(
        &mut self,
        options: LeagueSeasonScheduleOptions,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.inner
            .generate_schedule(options, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Regular Season Simulation
    // ---------------------------------------------------------------

    /// Simulates the entire season (regular season + playoffs if generated).
    #[wasm_bindgen(js_name = "sim")]
    pub fn sim(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim(rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates all remaining regular season weeks.
    #[wasm_bindgen(js_name = "simRegularSeason")]
    pub fn sim_regular_season(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim_regular_season(rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates all matchups in a single week.
    #[wasm_bindgen(js_name = "simWeek")]
    pub fn sim_week(&mut self, week: usize, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim_week(week, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single matchup to completion. Returns the game log as JSON.
    #[wasm_bindgen(js_name = "simMatchup")]
    pub fn sim_matchup(
        &mut self,
        week: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<CoreGame, JsError> {
        self.inner
            .sim_matchup(week, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single play of a matchup. Returns the game log as JSON
    /// if the game finished on this play, or `undefined` if still in progress.
    #[wasm_bindgen(js_name = "simPlay")]
    pub fn sim_play(
        &mut self,
        week: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<Option<CoreGame>, JsError> {
        self.inner
            .sim_play(week, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Playoff Generation & Simulation
    // ---------------------------------------------------------------

    /// Generates the playoff bracket.
    ///
    /// `options` is a plain JS object matching `LeagueSeasonPlayoffOptions`.
    #[wasm_bindgen(js_name = "generatePlayoffs")]
    pub fn generate_playoffs(
        &mut self,
        options: LeagueSeasonPlayoffOptions,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.inner
            .generate_playoffs(options, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a playoff preview given playoff options
    #[wasm_bindgen(js_name = "previewPlayoffs")]
    pub fn preview_playoffs(
        &self,
        options: LeagueSeasonPlayoffOptions,
    ) -> Result<LeagueSeasonPlayoffs, JsError> {
        self.inner
            .preview_playoffs(&options)
            .map_err(|e| JsError::new(&e))
    }

    /// Checks whether `generatePlayoffs` would accept the options for the
    /// season's teams and conferences, without generating anything.
    ///
    /// Returns the reason the options would be refused, or `undefined` if they
    /// would be accepted. The state of the season is not checked, so options
    /// can be checked before the season is played.
    #[wasm_bindgen(js_name = "checkPlayoffOptions")]
    pub fn check_playoff_options(&self, options: LeagueSeasonPlayoffOptions) -> Option<String> {
        self.inner.check_playoff_options(&options).err()
    }

    /// Generates the next playoff round (used for multi-round brackets).
    #[wasm_bindgen(js_name = "generateNextPlayoffRound")]
    pub fn generate_next_playoff_round(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .generate_next_playoff_round(rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates all remaining playoffs.
    #[wasm_bindgen(js_name = "simPlayoffs")]
    pub fn sim_playoffs(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim_playoffs(rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a full playoff round across all conference brackets.
    #[wasm_bindgen(js_name = "simPlayoffRound")]
    pub fn sim_playoff_round(
        &mut self,
        round: usize,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.inner
            .sim_playoff_round(round, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a full round in a single conference bracket.
    #[wasm_bindgen(js_name = "simPlayoffConferenceRound")]
    pub fn sim_playoff_conference_round(
        &mut self,
        conference: usize,
        round: usize,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.inner
            .sim_playoff_conference_round(conference, round, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single playoff matchup to completion. Returns game log as JSON.
    #[wasm_bindgen(js_name = "simPlayoffMatchup")]
    pub fn sim_playoff_matchup(
        &mut self,
        conference: usize,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<CoreGame, JsError> {
        self.inner
            .sim_playoff_matchup(conference, round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single play of a playoff matchup. Returns game log as JSON
    /// if the game finished, or `undefined` if still in progress.
    #[wasm_bindgen(js_name = "simPlayoffPlay")]
    pub fn sim_playoff_play(
        &mut self,
        conference: usize,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<Option<CoreGame>, JsError> {
        self.inner
            .sim_playoff_play(conference, round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a full round of the winners bracket.
    #[wasm_bindgen(js_name = "simWinnersBracketRound")]
    pub fn sim_winners_bracket_round(
        &mut self,
        round: usize,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.inner
            .sim_winners_bracket_round(round, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single winners bracket matchup to completion. Returns game log as JSON.
    #[wasm_bindgen(js_name = "simWinnersBracketMatchup")]
    pub fn sim_winners_bracket_matchup(
        &mut self,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<CoreGame, JsError> {
        self.inner
            .sim_winners_bracket_matchup(round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single play of a winners bracket matchup. Returns game log
    /// as JSON if the game finished, or `undefined` if still in progress.
    #[wasm_bindgen(js_name = "simWinnersBracketPlay")]
    pub fn sim_winners_bracket_play(
        &mut self,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<Option<CoreGame>, JsError> {
        self.inner
            .sim_winners_bracket_play(round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Query Methods
    // ---------------------------------------------------------------

    /// Returns the season weeks as a JSON array.
    #[wasm_bindgen(getter, unchecked_return_type = "LeagueSeasonWeek[]")]
    pub fn weeks(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.weeks())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the playoffs as a JSON object.
    #[wasm_bindgen(getter, unchecked_return_type = "LeagueSeasonPlayoffs")]
    pub fn playoffs(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.playoffs())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the overall standings as a JSON array of [teamId, record] pairs.
    #[wasm_bindgen(getter, unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn standings(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(&self.inner.standings())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the standings for a specific division as a JSON array.
    #[wasm_bindgen(js_name = "divisionStandings", unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn division_standings(
        &self,
        conf_index: usize,
        div_id: usize,
    ) -> Result<JsValue, JsError> {
        let standings = self
            .inner
            .division_standings(conf_index, div_id)
            .map_err(|e| JsError::new(&e))?;
        serde_wasm_bindgen::to_value(&standings).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the standings for a specific conference as a JSON array.
    #[wasm_bindgen(js_name = "conferenceStandings", unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn conference_standings(&self, conf_index: usize) -> Result<JsValue, JsError> {
        let standings = self
            .inner
            .conference_standings(conf_index)
            .map_err(|e| JsError::new(&e))?;
        serde_wasm_bindgen::to_value(&standings).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns a team's division record as a JSON object.
    #[wasm_bindgen(js_name = "divisionRecord")]
    pub fn division_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.inner
            .division_record(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's conference record as a JSON object.
    #[wasm_bindgen(js_name = "conferenceRecord")]
    pub fn conference_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.inner
            .conference_record(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns all matchups involving a team as a JSON object.
    #[wasm_bindgen(js_name = "teamMatchups")]
    pub fn team_matchups(&self, id: usize) -> Result<LeagueSeasonMatchups, JsError> {
        self.inner
            .team_matchups(id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's offensive stats totaled over its finished regular
    /// season games (all zero before its first).
    #[wasm_bindgen(js_name = "teamStats")]
    pub fn team_stats(&self, id: usize) -> Result<OffensiveStats, JsError> {
        self.inner
            .team_matchups(id)
            .map(|matchups| matchups.stats())
            .map_err(|e| JsError::new(&e))
    }

    /// Returns true if a team participated in the playoffs.
    #[wasm_bindgen(js_name = "teamInPlayoffs")]
    pub fn team_in_playoffs(&self, team_id: usize) -> Result<bool, JsError> {
        self.inner
            .team_in_playoffs(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's playoff record as a JSON object.
    #[wasm_bindgen(js_name = "playoffRecord")]
    pub fn playoff_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.inner
            .playoff_record(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns the current playoff picture given the playoff options
    #[wasm_bindgen(js_name = "playoffPicture")]
    pub fn playoff_picture(
        &self,
        options: LeagueSeasonPlayoffOptions,
    ) -> Result<PlayoffPicture, JsError> {
        self.inner
            .playoff_picture(&options)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns true if a team made it to the championship.
    #[wasm_bindgen(js_name = "teamInChampionship")]
    pub fn team_in_championship(&self, team_id: usize) -> Result<bool, JsError> {
        self.inner
            .team_in_championship(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's playoff status
    #[wasm_bindgen(js_name = "teamPlayoffStatus")]
    pub fn team_playoff_status(&self, team_id: usize) -> Result<PlayoffTeamStatus, JsError> {
        self.inner
            .team_playoff_status(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns the number of rounds the playoffs will have,
    #[wasm_bindgen(js_name = "playoffRounds")]
    pub fn playoff_rounds(&self) -> usize {
        self.inner.playoffs().num_rounds()
    }

    /// Returns true if a team won the championship.
    #[wasm_bindgen(js_name = "teamWonChampionship")]
    pub fn team_won_championship(&self, team_id: usize) -> Result<bool, JsError> {
        self.inner
            .team_won_championship(team_id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns the season as a JSON-serializable object.
    #[wasm_bindgen(js_name = "toJSON", unchecked_return_type = "LeagueSeasonData")]
    pub fn to_json(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(&self.inner)
            .map_err(|e| JsError::new(&e.to_string()))
    }
}

/// Returns the default playoff options.
///
/// Any option left out of the options passed to `generatePlayoffs` or
/// `checkPlayoffOptions` takes the value given here.
#[wasm_bindgen(js_name = "defaultPlayoffOptions")]
pub fn default_playoff_options() -> LeagueSeasonPlayoffOptions {
    LeagueSeasonPlayoffOptions::default()
}

impl Default for WasmLeagueSeason {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmLeagueSeason {
    /// Returns a reference to the inner `LeagueSeason`.
    pub fn inner(&self) -> &LeagueSeason {
        &self.inner
    }

    /// Returns a mutable reference to the inner `LeagueSeason`.
    pub fn inner_mut(&mut self) -> &mut LeagueSeason {
        &mut self.inner
    }

    /// Consumes the wrapper, returning the inner `LeagueSeason`.
    pub fn into_inner(self) -> LeagueSeason {
        self.inner
    }

    /// Creates a wrapper from an existing `LeagueSeason`.
    pub fn from_inner(inner: LeagueSeason) -> Self {
        WasmLeagueSeason { inner }
    }
}
