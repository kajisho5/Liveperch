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
  /** Read now, and the unit says Idle (crates/core/src/monitor.rs). */
  read_idle: boolean;
  road: Road;
  situation: Situation;
  since_last_reading_ms: number | null;
  numbers: Numbers | null;
  level: Level | null;
  /** A notice is on that nobody has acknowledged: "I have seen this" is shown. */
  unacknowledged: boolean;
  cache_not_returned: boolean;
  graph: Graph;
}

/** The event `unit-update`. */
export interface UnitUpdate {
  /** The unit's id in `UnitsShown`. */
  id: number;
  snapshot: Snapshot;
  reading_problem: string | null;
  record_problem: string | null;
  chime: Level | null;
}

/** The notices outside the window (crates/core/src/settings.rs). Both start off. */
export interface Settings {
  sound: boolean;
  tray: boolean;
}

/** One registered unit (src-tauri/src/main.rs). */
export interface UnitShown {
  id: number;
  name: string;
  address: string;
  destination_note: string;
}

/** The command `units`. */
export interface UnitsShown {
  units: UnitShown[];
  max: number;
  full: boolean;
  /** False when the file of units could not be read at the start. */
  can_change: boolean;
}

export type AddressRefusal = "empty" | "name" | "not_an_address" | "outside_lan" | "ipv6_link_local" | "ipv4_as_ipv6";
export type RegisterRefusal = "full" | "same_address";

/** Why `add_unit`, `change_unit`, `remove_unit` or `test_unit` did nothing. */
export type Refused =
  | { kind: "address"; refusal: AddressRefusal }
  | { kind: "register"; refusal: RegisterRefusal }
  | { kind: "file_not_read" }
  | { kind: "not_saved"; detail: string }
  | { kind: "gone" }
  | { kind: "tray_not_shown"; detail: string }
  | { kind: "no_record" }
  | { kind: "record_not_read"; detail: string }
  | { kind: "not_checked" }
  | { kind: "not_now"; why: LookWhy }
  | { kind: "no_release" }
  | { kind: "not_opened"; detail: string };

/** New versions (issue #19; crates/core/src/update.rs and release.rs, src-tauri/src/updates.rs). */
export type Consent = "not_asked" | "allowed" | "off";
export type LookWhy = "not_allowed" | "on_air" | "on_air_not_known" | "settings_from_copy" | "too_soon";
export type Release = { version: string; published: number; page: string; file: string | null };
export type Outcome =
  | { kind: "not_yet" }
  | { kind: "up_to_date" }
  | { kind: "newer"; release: Release; major: boolean }
  | { kind: "none_published" }
  | { kind: "limited" }
  | { kind: "failed"; why: string };
export type UpdateShown = {
  consent: Consent;
  outcome: Outcome;
  last_at: number | null;
  cannot_look: LookWhy | null;
  asking: boolean;
  from_copy: boolean;
  not_saved: string | null;
  version: string;
  os: "windows" | "macos" | "other";
};

/** "Test" (crates/core/src/trial.rs). */
export type Reach = { kind: "reached" } | { kind: "no_connection"; detail: string } | { kind: "no_reply" };

export interface ProductShown {
  product_name: string | null;
  software_version: string | null;
}

export type RestApi =
  | { kind: "not_tried" }
  | { kind: "answered"; product: ProductShown }
  | { kind: "answered_without_product" }
  | { kind: "status"; code: number; reason: string | null }
  | { kind: "not_readable"; detail: string };

export type Stream =
  | { kind: "not_tried" }
  | { kind: "read"; status: string }
  | { kind: "status"; code: number; reason: string | null }
  | { kind: "not_readable"; detail: string }
  | { kind: "no_connection"; detail: string }
  | { kind: "no_reply" };

export interface Trial {
  reach: Reach;
  rest_api: RestApi;
  stream: Stream;
  can_read: boolean;
}

/** The record screen (crates/core/src/history.rs, issue #15). */
export type NoticeKind =
  | "cache_rose"
  | "cache_stayed_high"
  | "interrupted"
  | "cache_very_high"
  | "cache_filling_fast"
  | "not_read_while_streaming";

export type Trend = "rising" | "going_down";

export type What =
  | { kind: "started"; word: string }
  | { kind: "status"; word: string; cache: number | null; then: Trend | null }
  | { kind: "cache_rose"; from: number; to: number; over_ms: number }
  | { kind: "notice"; notice: NoticeKind; level: Level; cache: number | null }
  | { kind: "not_read" }
  | { kind: "read_again"; word: string | null }
  | { kind: "acknowledged" };

export interface Happening {
  t: number;
  mark: Mark | null;
  what: What;
}

export interface HistoryPoint {
  t: number;
  /** Bits per second, as the unit returned it. Drawn by the report (crates/core), not here. */
  bitrate: number;
  cache: number | null;
  line: Line;
  tone: Tone;
}

export interface History {
  unit_name: string;
  unit_address: string;
  product_name: string | null;
  from: number;
  to: number;
  runs: HistoryPoint[][];
  marks: { t: number; mark: Mark }[];
  /** Newest first. */
  happened: Happening[];
  cut_short: boolean;
}

/** One of Liveperch's own files, as the self-check found it (crates/core/src/selfcheck.rs). */
export type FileCheck =
  | { kind: "ok" }
  | { kind: "missing" }
  | { kind: "used_copy"; why: string; kept_as: string | null; copy_saved_at: number | null }
  | { kind: "damaged"; why: string; kept_as: string | null }
  | { kind: "newer"; format: number; kept_as: string | null; used_copy: boolean };

export type FolderCheck = { kind: "writable" } | { kind: "not_writable"; detail: string };

export interface SelfCheck {
  checked_at: number;
  units: FileCheck;
  settings: FileCheck;
  records: FolderCheck;
  old_records_problem: string | null;
}

/** One record of Liveperch stopping unexpectedly (crates/core/src/crash.rs). */
export interface CrashRecord {
  format: number;
  at: number;
  app_version: string;
  os: string;
  message: string;
  location: string | null;
}

/** The command `self_check`. */
export interface CheckShown {
  check: SelfCheck;
  check_troubles: number;
  crashes: { records: CrashRecord[]; unreadable: number; unseen: number };
}
