// Mirrors src-tauri/src/model.rs (serde camelCase).
export type Status = "working" | "waiting" | "done" | "idle" | "error" | "unknown";

export interface Subagent {
  id: string;
  kind: string | null;
  description: string | null;
  model: string | null;
  status: Status;
  updatedAt: number | null;
  /** Crew member id when the agent type is one. */
  crew: string | null;
}

export interface Session {
  key: string;
  source: "paseo" | "local";
  agentId: string | null;
  sessionId: string | null;
  name: string | null;
  cwd: string;
  account: string | null;
  provider: string | null;
  status: Status;
  statusRaw: string;
  task: string | null;
  model: string | null;
  updatedAt: number | null;
  archived: boolean;
  pendingPermissions: number;
  subagents: Subagent[];
  /** Crew member the session ran as. */
  crew: string | null;
  /** Key of the Paseo agent that started this one, on any host. Missing in older snapshots. */
  parent?: string | null;
}

export interface Host {
  id: string;
  label: string;
  connected: boolean;
  error: string | null;
  local: boolean;
  sessions: Session[];
}

export interface UsageWindow {
  usedPercentage: number;
  resetsAt: number | null;
}

export interface Usage {
  fiveHour: UsageWindow | null;
  sevenDay: UsageWindow | null;
  updatedAt: number;
  source: string;
}

export interface Account {
  label: string;
  configDir: string;
  usage: Usage | null;
}

/** Another host's git sync file. */
export interface SyncedHost {
  hostId: string;
  writtenAt: number;
  accounts: Account[];
}

export interface Snapshot {
  hosts: Host[];
  accounts: Account[];
  takenAt: number;
  synced: SyncedHost[];
  crew: CrewMember[];
}

// Mirrors src-tauri/src/crew.rs.
export interface CrewMember {
  id: string;
  displayName: string;
  role: string;
  /** Body picture name in src/assets/avatars. */
  avatar: string;
  description: string;
  model: string | null;
  skills: string[];
  tools: string[];
  installed: "installed" | "missing" | "different";
}

export type CrewRequest = "install" | "remove";

export interface CrewChange {
  action: "create" | "write" | "overwrite" | "skip" | "remove" | "keep";
  path: string;
  before: string | null;
}

export interface CrewPlan {
  request: CrewRequest;
  changes: CrewChange[];
}

export interface NotifyConfig {
  waiting: boolean;
  done: boolean;
  error: boolean;
  limit: boolean;
  limitPercent: number;
}

export interface HostConfig {
  id: string;
  label: string;
  host: string | null;
  hostFile: string | null;
  local: boolean;
}

export interface SyncConfig {
  enabled: boolean;
  repo: string;
}

export interface AppConfig {
  paseoBin: string;
  hosts: HostConfig[];
  notify: NotifyConfig;
  sync: SyncConfig;
  notch: boolean;
}

export interface SwapState {
  settingsPath: string;
  backupPath: string;
  originalCommand: string;
  rosterCommand: string;
  swappedAt: number;
}

export interface SwapStatus {
  settingsPath: string;
  currentCommand: string | null;
  rosterCommand: string;
  swapped: boolean;
  state: SwapState | null;
}

// Mirrors src-tauri/src/autostart.rs.
export interface AutostartStatus {
  supported: boolean;
  enabled: boolean;
  location: string;
  command: string;
  stale: boolean;
}

// Mirrors src-tauri/src/accounts.rs.
export interface AccountInfo {
  label: string;
  configDir: string;
  email: string | null;
  provider: string | null;
  providerByRoster: boolean;
}

export type AccountRequest = {
  kind: "addAccount" | "removeAccount" | "registerProvider" | "unregisterProvider";
  name: string;
};

export interface AccountChange {
  action: "create" | "link" | "copy" | "skip" | "remove" | "edit";
  path: string;
  target: string | null;
}

export interface AccountPlan {
  request: AccountRequest;
  changes: AccountChange[];
  snippet: string | null;
  fingerprint: string | null;
}
