import { useCallback, useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateState = "idle" | "available" | "installing";

export function useUpdate() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [state, setState] = useState<UpdateState>("idle");

  useEffect(() => {
    if (!import.meta.env.PROD) return;
    let alive = true;
    check()
      .then((u) => {
        if (alive && u) {
          setUpdate(u);
          setState("available");
        }
      })
      .catch((e) => console.warn("[update] falha ao checar atualização", e));
    return () => {
      alive = false;
    };
  }, []);

  const install = useCallback(async () => {
    if (!update || state === "installing") return;
    setState("installing");
    try {
      await update.downloadAndInstall();
      await relaunch();
    } catch (e) {
      console.warn("[update] falha ao instalar atualização", e);
      setState("available");
    }
  }, [update, state]);

  return { state, version: update?.version, install };
}
