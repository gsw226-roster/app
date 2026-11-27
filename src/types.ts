// Mirrors src-tauri/src/model.rs (serde camelCase).
export type Status = "working" | "waiting" | "done" | "idle" | "error" | "unknown";

export interface Subagent {
  id: string;
  kind: string | null;
  description: string | null;
  model: string | null;
  status: Status;
  updatedAt: number | null;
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

export interface Snapshot {
  hosts: Host[];
  accounts: Account[];
  takenAt: number;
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

export interface AppConfig {
  paseoBin: string;
  hosts: HostConfig[];
  notify: NotifyConfig;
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
