/** The tools of Calendar, and what they give back. */

export interface List {
  id: string;
  name: string;
  color: string;
  visible: boolean;
  writable: boolean;
  account: string;
  provider: Provider;
}

export type Provider = "local" | "google" | "outlook" | "caldav" | "feed";

export interface Account {
  id: string;
  provider: Provider;
  name: string;
  trouble: string;
}

export interface Guest {
  email: string;
  name?: string;
  response: "" | "accepted" | "tentative" | "declined";
  organizer?: boolean;
  self?: boolean;
}

export interface CalEvent {
  id: string;
  title: string;
  start: string;
  end: string;
  calendar: string;
  description?: string;
  location?: string;
  url?: string;
  color?: string;
  repeat?: string;
  /** Set on every occurrence of a repeating event: when it would start. */
  occurrence?: string;
  /** It repeats, and only its calendar online knows how. */
  series?: boolean;
  timezone?: string;
  reminders?: number[];
  guests?: Guest[];
  /** The owner's own answer, when they are a guest. */
  response?: "unanswered" | "accepted" | "tentative" | "declined";
  status?: string;
  links?: string[];
  join?: string;
}

export interface Task {
  id: string;
  title: string;
  notes: string;
  list: string;
  due: string | null;
  minutes: number;
  completed: boolean;
  completed_at: string | null;
  priority: "high" | "normal" | "low";
  favorite: boolean;
  today: boolean;
  tags: string[];
  parent: string;
  subtasks: string[];
  reminders: number[];
  created: string;
  deleted: boolean;
}

export interface Space {
  id: string;
  name: string;
  events: string[];
  tasks: string[];
}

export interface Settings {
  calendar: string;
  reminders: number[];
  week_start: number;
  clock_24: boolean;
  timezone: string;
}

export interface Overview {
  version: number;
  unchanged?: true;
  lists: List[];
  accounts: Account[];
  settings: Settings;
  sign_in: { provider: Provider; error?: string } | null;
}

/** Something Yu proposes; it is done by calling its tool. */
export interface Change {
  tool: string;
  args: Record<string, unknown>;
  event?: CalEvent;
  before?: CalEvent & Task;
}

export interface Answer {
  id: string;
  status: "thinking" | "done" | "denied" | "failed";
  text?: string;
  error?: string;
  changes?: Change[];
}

interface Frame {
  layout: Record<string, unknown> | null;
  link: string;
  open: (link: string) => void;
  call: (name: string, args?: Record<string, unknown>) => Promise<any>;
}

declare global {
  interface Window {
    YuOsApp: {
      ready: Promise<unknown>;
      language: string;
      localized: (text: string, values?: Record<string, unknown>) => string;
      call: (name: string, args: Record<string, unknown>) => Promise<any>;
      /** Only in Calendar's own window. */
      window?: Frame;
    };
  }
}

export const t = (text: string, values?: Record<string, unknown>): string => window.YuOsApp.localized(text, values);

export const frame = (): Frame | undefined => window.YuOsApp.window;

export const call = <T = any>(name: string, args: Record<string, unknown> = {}): Promise<T> =>
  window.YuOsApp.call(`calendar.${name}`, args);

export const message = (error: unknown): string => (error instanceof Error ? error.message : String(error));
