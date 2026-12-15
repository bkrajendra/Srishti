import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { fetchEntity } from "../net/api";
import { useUi } from "../state/store";
import { controller } from "./controller";
import { WorldScene } from "./scene";

declare global {
  interface Window {
    /** Diagnostics for tests and the console; read-only view of what is rendered. */
    __srishti?: {
      counts: () => Record<string, number>;
      focus: (id: number) => void;
      moverPositions: () => Record<number, [number, number]>;
      humanClips: () => Record<number, string>;
      screenPoint: (id: number) => [number, number] | null;
      setCamera: (v: { x: number; z: number; radius: number; alpha?: number; beta?: number }) => void;
    };
  }
}

/** Mounts one Babylon engine and scene for the lifetime of the component. */
export function WorldView() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const selected = useUi((s) => s.selected);
  const follow = useUi((s) => s.follow);
  const sceneRef = useRef<WorldScene | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const scene = new WorldScene(canvas, (id) => useUi.getState().select(id));
    sceneRef.current = scene;
    scene.onView = (rect) => controller.setView(rect);
    controller.attach(scene);
    window.__srishti = {
      counts: () => scene.counts(),
      focus: (id: number) => scene.focus(id),
      moverPositions: () => scene.moverPositions(),
      humanClips: () => scene.humanClips(),
      screenPoint: (id: number) => scene.screenPoint(id),
      setCamera: (v) => scene.setCamera(v),
    };
    return () => {
      controller.attach(null);
      delete window.__srishti;
      scene.dispose();
      sceneRef.current = null;
    };
  }, []);

  // Same query as the Inspector, so the health ring adds no extra requests.
  const { data } = useQuery({
    queryKey: ["entity", selected],
    queryFn: () => fetchEntity(selected as number),
    enabled: selected !== null,
    refetchInterval: 1000,
    retry: false,
  });
  const health = data && data.id === selected ? (data.human?.vitals.health ?? data.animal?.vitals.health ?? null) : null;

  useEffect(() => sceneRef.current?.setSelected(selected), [selected]);
  useEffect(() => sceneRef.current?.setSelectedHealth(health), [health, selected]);
  useEffect(() => sceneRef.current?.setFollow(follow), [follow]);

  return <canvas ref={canvasRef} data-world className="block h-full w-full" aria-label="Live 3D view of the world" />;
}
