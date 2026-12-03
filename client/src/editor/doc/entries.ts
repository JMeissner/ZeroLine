// What the file server lists: a map in the Open dialog (when it last changed, ms since 1970,
// and how many missions it has) and a map's mission (its id and briefing name).
export type MapEntry = { name: string; modified: number; missions: number };
export type MissionEntry = { id: string; name: string; modified: number };
