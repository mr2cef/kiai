// The one running download of a net. It goes on when the dialog that
// started it is closed, and shows up again wherever that net is offered.

import { api, onDownloadProgress } from "../api";
import type { ModelsInfo } from "../types";

class Download {
  /** Catalog id of the net being downloaded. */
  id = $state<string | null>(null);
  received = $state(0);
  total = $state<number | null>(null);
  #running: Promise<ModelsInfo | null> | null = null;
  #listening = false;

  /** Downloads a net. `null`: the user cancelled. */
  run(id: string): Promise<ModelsInfo | null> {
    this.#listen();
    this.id = id;
    this.received = 0;
    this.total = null;
    this.#running = api
      .downloadModel(id)
      .catch((e) => {
        if (String(e).includes("cancelled")) return null;
        throw e;
      })
      .finally(() => {
        this.id = null;
        this.#running = null;
      });
    return this.#running;
  }

  /** The nets after the download that is running now, if any. */
  async result(): Promise<ModelsInfo | null> {
    return (await this.#running?.catch(() => null)) ?? null;
  }

  cancel = () => void api.cancelDownload();

  #listen() {
    if (this.#listening) return;
    this.#listening = true;
    onDownloadProgress((p) => {
      this.received = p.received;
      this.total = p.total;
    });
  }
}

export const download = new Download();
