// The net list in the engine settings (ADR 0008): one row per catalog net,
// then the user's own nets. Pure, so it is tested without the UI.

import type { Backend, ModelsInfo } from "../types";

export type NetRow = {
  /** File name: what is saved in `engine.toml`. */
  file: string;
  label: string;
  hint: string;
  /** Download size for catalog nets that are not installed yet. */
  sizeMb: number | null;
  installed: boolean;
  /** Catalog id; null for the user's own nets. */
  catalogId: string | null;
  recommended: boolean;
  removable: boolean;
};

export function netRows(m: ModelsInfo, backend: Backend): NetRow[] {
  const rows: NetRow[] = m.catalog.map((c) => ({
    file: c.file,
    label: c.label,
    hint: c.hint,
    sizeMb: c.sizeMb,
    installed: c.installed,
    catalogId: c.id,
    recommended: c.recommendedFor === backend,
    removable: m.removable.includes(c.file),
  }));
  for (const n of m.others) {
    // KIAI_KATAGO_MODEL may point at a net of the catalog.
    const listed = rows.find((r) => r.file === n.file);
    if (listed) {
      listed.installed = true;
      continue;
    }
    rows.push({
      file: n.file,
      label: n.label,
      hint:
        n.origin === "external"
          ? n.path
          : `Your own net · ${(n.bytes / 1_000_000).toFixed(0)} MB`,
      sizeMb: null,
      installed: true,
      catalogId: null,
      recommended: false,
      removable: m.removable.includes(n.file),
    });
  }
  return rows;
}

/**
 * The row to select at first: the running net, else (nothing installed)
 * the net suggested for the backend, so the wizard offers the right download.
 * On first start nothing runs yet: the suggested net, if it is installed.
 */
export function initialNet(
  m: ModelsInfo,
  backend: Backend,
  firstStart = false,
): string | null {
  const rec = m.catalog.find((c) => c.recommendedFor === backend);
  if (firstStart && rec?.installed && !m.envOverride) return rec.file;
  if (m.active) return m.active;
  return rec?.file ?? m.catalog[0]?.file ?? null;
}

/** What `engine.toml` should store for a selected file (null = default). */
export function modelChoice(m: ModelsInfo, file: string | null): string | null {
  if (!file) return null;
  const ext = m.others.find((n) => n.file === file && n.origin === "external");
  return ext ? ext.path : file;
}
