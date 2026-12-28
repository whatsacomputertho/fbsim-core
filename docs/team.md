# Team module

The `team` module defines the `FootballTeam` struct and its sub-structs.

# FootballTeam struct

The `FootballTeam` struct represents a football team. The `FootballTeamRaw` struct implements a `validate` method as well as a `TryFrom` trait implementation for `FootballTeamRaw -> FootballTeam` in which the `FootballTeamRaw` properties are validated before the type conversion.

A team may also carry an optional `logo` (a URL, a data URL included) and an optional `color` (a hex color of the form `#rrggbb`, checked by `validate`) for displaying it. Both are left out of the team's JSON when absent, so files written before they existed still read, and the simulation ignores them.

# Team sub-structs

A `FootballTeam` is made up of the following sub-structs as struct properties
- `FootballTeamCoach`: (`coach` module) Represents the coach's playcalling / decision making behavior
- `FootballTeamOffense`: (`offense` module) Represents the offense's skill levels
- `FootballTeamDefense`: (`defense` module) Represents the defense's skill levels
