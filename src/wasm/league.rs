//! WASM bridge types for top-level league management.
//!
//! These types provide JavaScript/TypeScript-compatible wrappers around the
//! core fbsim-core Rust types. They are intended exclusively for JS/TS
//! consumers via WebAssembly and are not part of the public Rust API.
//!
//! Feature-gated behind the `wasm` Cargo feature. Compiled to WebAssembly
//! via `wasm-pack`.

use wasm_bindgen::prelude::*;

use crate::game::play::Game as CoreGame;
use crate::game::stat::OffensiveStats;
use crate::league::matchup::{LeagueMatchups, LeagueTeamRecord};
use crate::league::season::matchup::LeagueSeasonMatchups;
use crate::league::season::playoffs::picture::PlayoffPicture;
use crate::league::season::playoffs::{LeagueSeasonPlayoffs, PlayoffTeamStatus};
use crate::league::season::{LeagueSeason, LeagueSeasonPlayoffOptions, LeagueSeasonScheduleOptions};
use crate::league::League;
use crate::team::FootballTeam;
use crate::wasm::conference::WasmLeagueConference;
use crate::wasm::rng::WasmRng;
use crate::wasm::team::WasmFootballTeam;

/// A WASM-friendly wrapper around `League`.
#[wasm_bindgen(js_name = "League")]
pub struct WasmLeague {
    inner: League,
}

#[wasm_bindgen(js_class = "League")]
impl WasmLeague {
    // ---------------------------------------------------------------
    // Construction & Serialization
    // ---------------------------------------------------------------

    /// Creates a new empty league.
    #[wasm_bindgen(constructor)]
    pub fn new() -> WasmLeague {
        WasmLeague {
            inner: League::new(),
        }
    }

    /// Serializes the league to a JSON-compatible JS value.
    #[wasm_bindgen(js_name = "toJSON", unchecked_return_type = "LeagueData")]
    pub fn to_json(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(&self.inner)
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Read a League from JSON text, presumably read from a file
    #[wasm_bindgen(js_name = "fromFileText")]
    pub fn from_file_text(text: &str) -> Result<WasmLeague, JsError> {
        let inner = League::from_file_text(text).map_err(|e| JsError::new(&e))?;
        Ok(WasmLeague { inner })
    }

    /// Convert the league to a JSON string for writing to a JSON file
    #[wasm_bindgen(js_name = "toFileText")]
    pub fn to_file_text(&self) -> Result<String, JsError> {
        self.inner.to_file_text().map_err(|e| JsError::new(&e))
    }

    /// Get the league's name
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> Option<String> {
        self.inner.name().map(String::from)
    }

    /// Set the league's name, or clear it with undefined. Throws for a name
    /// over 64 characters.
    #[wasm_bindgen(setter)]
    pub fn set_name(&mut self, name: Option<String>) -> Result<(), JsError> {
        self.inner.set_name(name).map_err(|e| JsError::new(&e))
    }

    /// Deserializes a league from a JSON-compatible JS value.
    #[wasm_bindgen(js_name = "fromJSON")]
    pub fn from_json(#[wasm_bindgen(unchecked_param_type = "LeagueData")] value: JsValue) -> Result<WasmLeague, JsError> {
        let inner: League =
            serde_wasm_bindgen::from_value(value).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(WasmLeague { inner })
    }

    // ---------------------------------------------------------------
    // Team Management
    // ---------------------------------------------------------------

    /// Adds a new team to the league (auto-assigns an ID).
    #[wasm_bindgen(js_name = "addTeam")]
    pub fn add_team(&mut self) {
        self.inner.add_team();
    }

    /// Returns the league teams as a JS `Map` from team ID to team.
    #[wasm_bindgen(getter, unchecked_return_type = "Map<number, LeagueTeam>")]
    pub fn teams(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.teams())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns a specific team as a JSON object, or `undefined` if not found.
    #[wasm_bindgen(js_name = "getTeam", unchecked_return_type = "LeagueTeam | undefined")]
    pub fn get_team(&self, id: usize) -> Result<JsValue, JsError> {
        match self.inner.team(id) {
            Some(team) => serde_wasm_bindgen::to_value(team)
                .map_err(|e| JsError::new(&e.to_string())),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    // ---------------------------------------------------------------
    // Season Management
    // ---------------------------------------------------------------

    /// Returns a league team as it was in the most recent season it played
    #[wasm_bindgen(js_name = "latestTeam")]
    pub fn latest_team(&self, id: usize) -> Option<FootballTeam> {
        self.inner.latest_team(id).cloned()
    }

    /// Get a team's season results over all of the seasons it has appeared in
    #[wasm_bindgen(js_name = "teamSeasonResults", unchecked_return_type = "LeagueTeamSeasonResult[]")]
    pub fn team_season_results(&self, id: usize) -> Result<JsValue, JsError> {
        let results = self.inner.team_season_results(id).map_err(|e| JsError::new(&e))?;
        serde_wasm_bindgen::to_value(&results).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Creates a new season (archives the current one if complete).
    #[wasm_bindgen(js_name = "addSeason")]
    pub fn add_season(&mut self) -> Result<(), JsError> {
        self.inner.add_season().map_err(|e| JsError::new(&e))
    }

    /// Start the next season using the same settings and structure as a
    /// previous season
    #[wasm_bindgen(js_name = "addSeasonFrom")]
    pub fn add_season_from(&mut self, year: usize) -> Result<(), JsError> {
        self.inner.add_season_from(year).map_err(|e| JsError::new(&e))
    }

    /// The team that won the championship of the season of the given year;
    /// undefined until it is played. Errors for a year with no season.
    #[wasm_bindgen(js_name = "seasonChampion")]
    pub fn season_champion(&self, year: usize) -> Result<Option<usize>, JsError> {
        self.inner
            .season(year)
            .map(|season| season.champion())
            .ok_or_else(|| JsError::new(&format!("No season found with year {}", year)))
    }

    /// Sets the current season's playoff options before the first playoff
    /// game is played
    #[wasm_bindgen(js_name = "setPlayoffOptions")]
    pub fn set_playoff_options(&mut self, options: LeagueSeasonPlayoffOptions) -> Result<(), JsError> {
        self.season_mut()?.set_playoff_options(options).map_err(|e| JsError::new(&e))
    }

    /// Returns the current season as a JSON object, or `undefined` if none.
    #[wasm_bindgen(getter, js_name = "currentSeason", unchecked_return_type = "LeagueSeasonData | undefined")]
    pub fn current_season(&self) -> Result<JsValue, JsError> {
        match self.inner.current_season() {
            Some(season) => serde_wasm_bindgen::to_value(season)
                .map_err(|e| JsError::new(&e.to_string())),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    /// Returns the past seasons as a JSON array.
    #[wasm_bindgen(getter, unchecked_return_type = "LeagueSeasonData[]")]
    pub fn seasons(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(self.inner.seasons())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns a specific season by year as JSON, or `undefined` if not found.
    #[wasm_bindgen(js_name = "getSeason", unchecked_return_type = "LeagueSeasonData | undefined")]
    pub fn get_season(&self, year: usize) -> Result<JsValue, JsError> {
        match self.inner.season(year) {
            Some(season) => serde_wasm_bindgen::to_value(season)
                .map_err(|e| JsError::new(&e.to_string())),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    /// Returns a specific week as JSON, or `undefined` if not found.
    #[wasm_bindgen(js_name = "getWeek", unchecked_return_type = "LeagueSeasonWeek | undefined")]
    pub fn get_week(&self, year: usize, week: usize) -> Result<JsValue, JsError> {
        match self.inner.week(year, week) {
            Some(w) => serde_wasm_bindgen::to_value(w)
                .map_err(|e| JsError::new(&e.to_string())),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    /// Returns a specific matchup as JSON, or `undefined` if not found.
    #[wasm_bindgen(js_name = "getMatchup", unchecked_return_type = "LeagueSeasonMatchup | undefined")]
    pub fn get_matchup(
        &self,
        year: usize,
        week: usize,
        matchup: usize,
    ) -> Result<JsValue, JsError> {
        match self.inner.matchup(year, week, matchup) {
            Some(m) => serde_wasm_bindgen::to_value(m)
                .map_err(|e| JsError::new(&e.to_string())),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    // ---------------------------------------------------------------
    // Season Team & Conference Management
    // ---------------------------------------------------------------

    /// Adds a team roster to the current season.
    #[wasm_bindgen(js_name = "addSeasonTeam")]
    pub fn add_season_team(
        &mut self,
        id: usize,
        team: &WasmFootballTeam,
    ) -> Result<(), JsError> {
        self.inner
            .add_season_team(id, team.inner().clone())
            .map_err(|e| JsError::new(&e))
    }

    /// Adds a conference to the current season (takes ownership).
    #[wasm_bindgen(js_name = "addConference")]
    pub fn add_conference(
        &mut self,
        conference: WasmLeagueConference,
    ) -> Result<(), JsError> {
        let season = self
            .inner
            .current_season_mut()
            .as_mut()
            .ok_or_else(|| JsError::new("No current season"))?;
        season
            .add_conference(conference.into_inner())
            .map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Schedule & Simulation
    // ---------------------------------------------------------------

    /// Renames a conference before the schedule is generated
    #[wasm_bindgen(js_name = "renameConference")]
    pub fn rename_conference(&mut self, conference: usize, name: String) -> Result<(), JsError> {
        self.season_mut()?.rename_conference(conference, &name).map_err(|e| JsError::new(&e))
    }

    /// Adds a new empty division to a conference before the scheudle
    /// is generated
    #[wasm_bindgen(js_name = "addDivision")]
    pub fn add_division(&mut self, conference: usize, name: String) -> Result<usize, JsError> {
        self.season_mut()?.add_division(conference, &name).map_err(|e| JsError::new(&e))
    }

    /// Renames a division in a conference before the schedule is generated
    #[wasm_bindgen(js_name = "renameDivision")]
    pub fn rename_division(&mut self, conference: usize, division: usize, name: String) -> Result<(), JsError> {
        self.season_mut()?.rename_division(conference, division, &name).map_err(|e| JsError::new(&e))
    }

    /// Removes a division from a conference before the schedule is generated
    #[wasm_bindgen(js_name = "removeDivision")]
    pub fn remove_division(&mut self, conference: usize, division: usize) -> Result<(), JsError> {
        self.season_mut()?.remove_division(conference, division).map_err(|e| JsError::new(&e))
    }

    /// Places a season team in a division and removes it from its previous
    /// division. Errors once the schedule is generated.
    #[wasm_bindgen(js_name = "assignTeam")]
    pub fn assign_team(&mut self, team_id: usize, conference: usize, division: usize) -> Result<(), JsError> {
        self.season_mut()?
            .assign_team(team_id, conference, division)
            .map_err(|e| JsError::new(&e))
    }

    /// Validates schedule options against the league size and sructure
    #[wasm_bindgen(js_name = "checkScheduleOptions")]
    pub fn check_schedule_options(
        &self,
        options: LeagueSeasonScheduleOptions,
    ) -> Result<Option<String>, JsError> {
        Ok(self.season()?.check_schedule_options(&options).err())
    }

    /// Generates the schedule for the current season.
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

    /// Simulates the entire current season.
    #[wasm_bindgen(js_name = "sim")]
    pub fn sim(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim(rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single week of the current season.
    #[wasm_bindgen(js_name = "simWeek")]
    pub fn sim_week(&mut self, week: usize, rng: &mut WasmRng) -> Result<(), JsError> {
        self.inner
            .sim_week(week, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a single matchup of the current season. Returns game log as JSON.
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

    /// Simulates a single play of a matchup. Returns game log as JSON if the
    /// game finished on this play, or `undefined` if still in progress.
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

    /// Simulates all remaining regular season weeks of the current season.
    #[wasm_bindgen(js_name = "simRegularSeason")]
    pub fn sim_regular_season(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.sim_regular_season(rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Current Season Playoffs
    // ---------------------------------------------------------------

    /// Generates the current season's playoff bracket using the season's
    /// stored playoff options
    #[wasm_bindgen(js_name = "generatePlayoffs")]
    pub fn generate_playoffs(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.generate_playoffs(rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    /// Returns a playoff preview given playoff options
    #[wasm_bindgen(js_name = "previewPlayoffs")]
    pub fn preview_playoffs(
        &self,
        options: LeagueSeasonPlayoffOptions,
    ) -> Result<LeagueSeasonPlayoffs, JsError> {
        self.season()?.preview_playoffs(&options).map_err(|e| JsError::new(&e))
    }

    /// Checks whether `generatePlayoffs` would accept the options for the
    /// current season's teams and conferences, without generating anything.
    /// Returns the reason the options would be refused, or `undefined` if they
    /// would be accepted.
    #[wasm_bindgen(js_name = "checkPlayoffOptions")]
    pub fn check_playoff_options(
        &self,
        options: LeagueSeasonPlayoffOptions,
    ) -> Result<Option<String>, JsError> {
        Ok(self.season()?.check_playoff_options(&options).err())
    }

    /// Generates the next round of the current season's playoffs.
    #[wasm_bindgen(js_name = "generateNextPlayoffRound")]
    pub fn generate_next_playoff_round(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.generate_next_playoff_round(rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    /// Simulates all of the current season's remaining playoffs.
    #[wasm_bindgen(js_name = "simPlayoffs")]
    pub fn sim_playoffs(&mut self, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.sim_playoffs(rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    /// Simulates a playoff round of the current season across all
    /// conference brackets.
    #[wasm_bindgen(js_name = "simPlayoffRound")]
    pub fn sim_playoff_round(&mut self, round: usize, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.sim_playoff_round(round, rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    /// Simulates a round of one of the current season's conference brackets.
    #[wasm_bindgen(js_name = "simPlayoffConferenceRound")]
    pub fn sim_playoff_conference_round(
        &mut self,
        conference: usize,
        round: usize,
        rng: &mut WasmRng,
    ) -> Result<(), JsError> {
        self.season_mut()?
            .sim_playoff_conference_round(conference, round, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a playoff matchup of the current season to completion.
    /// Returns the game log.
    #[wasm_bindgen(js_name = "simPlayoffMatchup")]
    pub fn sim_playoff_matchup(
        &mut self,
        conference: usize,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<CoreGame, JsError> {
        self.season_mut()?
            .sim_playoff_matchup(conference, round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a play of a playoff matchup of the current season. Returns
    /// the game log if the game finished on this play, or `undefined` if it
    /// is still in progress.
    #[wasm_bindgen(js_name = "simPlayoffPlay")]
    pub fn sim_playoff_play(
        &mut self,
        conference: usize,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<Option<CoreGame>, JsError> {
        self.season_mut()?
            .sim_playoff_play(conference, round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a round of the current season's winners bracket.
    #[wasm_bindgen(js_name = "simWinnersBracketRound")]
    pub fn sim_winners_bracket_round(&mut self, round: usize, rng: &mut WasmRng) -> Result<(), JsError> {
        self.season_mut()?.sim_winners_bracket_round(round, rng.inner_mut()).map_err(|e| JsError::new(&e))
    }

    /// Simulates a winners bracket matchup of the current season to
    /// completion. Returns the game log.
    #[wasm_bindgen(js_name = "simWinnersBracketMatchup")]
    pub fn sim_winners_bracket_matchup(
        &mut self,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<CoreGame, JsError> {
        self.season_mut()?
            .sim_winners_bracket_matchup(round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    /// Simulates a play of a winners bracket matchup of the current season.
    /// Returns the game log if the game finished on this play, or `undefined`
    /// if it is still in progress.
    #[wasm_bindgen(js_name = "simWinnersBracketPlay")]
    pub fn sim_winners_bracket_play(
        &mut self,
        round: usize,
        matchup: usize,
        rng: &mut WasmRng,
    ) -> Result<Option<CoreGame>, JsError> {
        self.season_mut()?
            .sim_winners_bracket_play(round, matchup, rng.inner_mut())
            .map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Current Season Queries
    // ---------------------------------------------------------------

    /// Returns the current season's overall standings as [teamId, record]
    /// pairs.
    #[wasm_bindgen(unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn standings(&self) -> Result<JsValue, JsError> {
        serde_wasm_bindgen::to_value(&self.season()?.standings())
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the current season's standings for a division.
    #[wasm_bindgen(js_name = "divisionStandings", unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn division_standings(&self, conf_index: usize, div_id: usize) -> Result<JsValue, JsError> {
        let standings = self
            .season()?
            .division_standings(conf_index, div_id)
            .map_err(|e| JsError::new(&e))?;
        serde_wasm_bindgen::to_value(&standings).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns the current season's standings for a conference.
    #[wasm_bindgen(js_name = "conferenceStandings", unchecked_return_type = "[number, LeagueTeamRecord][]")]
    pub fn conference_standings(&self, conf_index: usize) -> Result<JsValue, JsError> {
        let standings = self
            .season()?
            .conference_standings(conf_index)
            .map_err(|e| JsError::new(&e))?;
        serde_wasm_bindgen::to_value(&standings).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns a team's division record in the current season.
    #[wasm_bindgen(js_name = "divisionRecord")]
    pub fn division_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.season()?.division_record(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns a team's conference record in the current season.
    #[wasm_bindgen(js_name = "conferenceRecord")]
    pub fn conference_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.season()?.conference_record(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns the current season's playoff picture for the playoff options.
    #[wasm_bindgen(js_name = "playoffPicture")]
    pub fn playoff_picture(&self, options: LeagueSeasonPlayoffOptions) -> Result<PlayoffPicture, JsError> {
        self.season()?.playoff_picture(&options).map_err(|e| JsError::new(&e))
    }

    /// Returns true if a team is in the current season's playoffs.
    #[wasm_bindgen(js_name = "teamInPlayoffs")]
    pub fn team_in_playoffs(&self, team_id: usize) -> Result<bool, JsError> {
        self.season()?.team_in_playoffs(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns a team's playoff record in the current season (see
    /// `teamPlayoffRecord` for all seasons).
    #[wasm_bindgen(js_name = "playoffRecord")]
    pub fn playoff_record(&self, team_id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.season()?.playoff_record(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns where a team stands in the current season's playoffs.
    #[wasm_bindgen(js_name = "teamPlayoffStatus")]
    pub fn team_playoff_status(&self, team_id: usize) -> Result<PlayoffTeamStatus, JsError> {
        self.season()?.team_playoff_status(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns the number of rounds the current season's playoffs will have,
    /// generated or not.
    #[wasm_bindgen(js_name = "playoffRounds")]
    pub fn playoff_rounds(&self) -> Result<usize, JsError> {
        Ok(self.season()?.playoffs().num_rounds())
    }

    /// Returns true if a team is in the current season's championship.
    #[wasm_bindgen(js_name = "teamInChampionship")]
    pub fn team_in_championship(&self, team_id: usize) -> Result<bool, JsError> {
        self.season()?.team_in_championship(team_id).map_err(|e| JsError::new(&e))
    }

    /// Returns true if a team won the current season's championship.
    #[wasm_bindgen(js_name = "teamWonChampionship")]
    pub fn team_won_championship(&self, team_id: usize) -> Result<bool, JsError> {
        self.season()?.team_won_championship(team_id).map_err(|e| JsError::new(&e))
    }

    // ---------------------------------------------------------------
    // Cross-Season Queries
    // ---------------------------------------------------------------

    /// Returns all matchups for a team across all seasons as JSON.
    #[wasm_bindgen(js_name = "teamMatchups")]
    pub fn team_matchups(&self, id: usize) -> Result<LeagueMatchups, JsError> {
        self.inner
            .team_matchups(id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns all matchups for a team in a specific season as JSON.
    #[wasm_bindgen(js_name = "teamSeasonMatchups")]
    pub fn team_season_matchups(
        &self,
        id: usize,
        year: usize,
    ) -> Result<LeagueSeasonMatchups, JsError> {
        self.inner
            .team_season_matchups(id, year)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's offensive stats totaled over its finished regular
    /// season games in every season, the current one included (all zero
    /// before its first).
    #[wasm_bindgen(js_name = "teamStats")]
    pub fn team_stats(&self, id: usize) -> Result<OffensiveStats, JsError> {
        self.inner
            .team_matchups(id)
            .map(|matchups| matchups.stats())
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's offensive stats totaled over its finished regular
    /// season games in one season (all zero before its first).
    #[wasm_bindgen(js_name = "teamSeasonStats")]
    pub fn team_season_stats(&self, id: usize, year: usize) -> Result<OffensiveStats, JsError> {
        self.inner
            .team_season_matchups(id, year)
            .map(|matchups| matchups.stats())
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's all-time playoff record as JSON.
    #[wasm_bindgen(js_name = "teamPlayoffRecord")]
    pub fn team_playoff_record(&self, id: usize) -> Result<LeagueTeamRecord, JsError> {
        self.inner
            .team_playoff_record(id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's total championship appearances.
    #[wasm_bindgen(js_name = "teamChampionshipAppearances")]
    pub fn team_championship_appearances(&self, id: usize) -> Result<usize, JsError> {
        self.inner
            .team_championship_appearances(id)
            .map_err(|e| JsError::new(&e))
    }

    /// Returns a team's total championship wins.
    #[wasm_bindgen(js_name = "teamChampionshipWins")]
    pub fn team_championship_wins(&self, id: usize) -> Result<usize, JsError> {
        self.inner
            .team_championship_wins(id)
            .map_err(|e| JsError::new(&e))
    }
}

impl Default for WasmLeague {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmLeague {
    /// The current season, for the calls on it
    fn season(&self) -> Result<&LeagueSeason, JsError> {
        self.inner
            .current_season()
            .as_ref()
            .ok_or_else(|| JsError::new("No current season"))
    }

    /// The current season, for the calls that change it
    fn season_mut(&mut self) -> Result<&mut LeagueSeason, JsError> {
        self.inner
            .current_season_mut()
            .as_mut()
            .ok_or_else(|| JsError::new("No current season"))
    }

    /// Returns a reference to the inner `League`.
    pub fn inner(&self) -> &League {
        &self.inner
    }

    /// Returns a mutable reference to the inner `League`.
    pub fn inner_mut(&mut self) -> &mut League {
        &mut self.inner
    }

    /// Consumes the wrapper, returning the inner `League`.
    pub fn into_inner(self) -> League {
        self.inner
    }

    /// Creates a wrapper from an existing `League`.
    pub fn from_inner(inner: League) -> Self {
        WasmLeague { inner }
    }
}
