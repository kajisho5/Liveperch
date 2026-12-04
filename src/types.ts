// What the app sends the window. These mirror the core's types (crates/core/src/monitor.rs and
// screen.rs) as serde writes them. The window decides nothing: it writes sentences from these
// and draws them.

export type Line = "dotted" | "amber_dashed" | "white_solid" | "red_dashed";
export type Mark = "not_yet" | "reconnecting" | "normal" | "look_at_this" | "stopped";
export type Tone = "plain" | "amber" | "red";
export type Level = "look_at_this" | "right_now";

export interface Road {
  into_cache: Line;
  out: Line;
  mark: Mark;
  tone: Tone;
}

export type NotReadBecause =
  | { kind: "no_reply" }
  | { kind: "no_connection" }
  | { kind: "http_status"; code: number }
  | { kind: "reply_not_readable"; detail: string };

/** Times are milliseconds since 1970 on this PC's clock. */
export type Situation =
  | { kind: "never_read"; because: NotReadBecause | null }
  | {
      kind: "not_read";
      last_read_at: number;
      last_status: string;
      for_ms: number;
      look: boolean;
      because: NotReadBecause | null;
    }
  | { kind: "interrupted"; since: number | null; for_ms: number | null; cache: number | null; full_in_ms: number | null }
  | { kind: "flushing"; since: number | null; cache_then: number | null; cache_now: number | null; going_down: boolean }
  | { kind: "connecting"; since: number | null }
  | { kind: "idle" }
  | { kind: "unknown_word"; word: string }
  | {
      kind: "cache_notice";
      level: Level;
      low: number;
      low_at: number;
      high: number;
      now: number;
      full_in_ms: number | null;
    }
  | { kind: "cache_not_returned" }
  | { kind: "calm" };

export interface GraphPoint {
  t: number;
  bitrate: number;
  cache: number | null;
  tone: Tone;
}

export interface GraphMark {
  t: number;
  level: Level;
}

export interface Graph {
  from: number;
  to: number;
  runs: GraphPoint[][];
  marks: GraphMark[];
}

export interface Numbers {
  bitrate: number;
  cache: number | null;
  /** Seconds, as the unit returned it. */
  duration: number | null;
}

export interface Snapshot {
  name: string;
  address: string;
  product_name: string | null;
  software_version: string | null;
  status: string | null;
  road: Road;
  situation: Situation;
  since_last_reading_ms: number | null;
  numbers: Numbers | null;
  level: Level | null;
  cache_not_returned: boolean;
  graph: Graph;
}

/** The event `unit-update`. */
export interface UnitUpdate {
  index: number;
  snapshot: Snapshot;
  reading_problem: string | null;
  record_problem: string | null;
}

/** The command `units`. */
export interface UnitShown {
  name: string;
  address: string;
  destination_note: string;
}
