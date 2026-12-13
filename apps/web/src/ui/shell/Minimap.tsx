import { useEffect, useRef } from "react";
import { useUi } from "../../state/store";
import { tileColour } from "../../world3d/terrain";
import { controller } from "../../world3d/controller";
import { Icon } from "./Icon";

const W = 216;
const REFRESH_MS = 200;

/**
 * Bottom right: the whole map from above, north (far side of the default view) at the top,
 * with settlements, the selection and the part in view. Click or drag to look elsewhere.
 */
export function Minimap() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const ground = useRef<{ key: string; img: HTMLCanvasElement } | null>(null);
  const hasWorld = useUi((s) => s.status !== null);

  useEffect(() => {
    let raf = 0;
    let last = 0;
    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      if (now - last < REFRESH_MS) return;
      last = now;
      const canvas = canvasRef.current;
      const t = controller.terrain();
      if (!canvas || !t) return;
      const key = `${t.width}x${t.height}:${t.tiles.length}:${t.elevation[0]}:${t.elevation[t.elevation.length - 1]}`;
      if (ground.current?.key !== key) ground.current = { key, img: paintGround(t) };
      const h = Math.round((W * t.height) / t.width);
      if (canvas.height !== h * 2) {
        canvas.width = W * 2;
        canvas.height = h * 2;
        canvas.style.height = `${h}px`;
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const sx = canvas.width / t.width;
      const sy = canvas.height / t.height;
      const px = (x: number) => x * sx;
      const py = (y: number) => canvas.height - y * sy;
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(ground.current.img, 0, 0, canvas.width, canvas.height);

      const ui = useUi.getState();
      for (const s of ui.status?.population.settlements ?? []) {
        ctx.beginPath();
        ctx.arc(px(s.x), py(s.y), Math.max(4, s.radius * sx), 0, Math.PI * 2);
        ctx.lineWidth = s.id === ui.settlement ? 4 : 2.5;
        ctx.strokeStyle = "rgba(247, 207, 74, 0.95)";
        ctx.stroke();
      }
      const scene = controller.view();
      if (!scene) return;
      if (ui.selected !== null) {
        const p = scene.moverPositions()[ui.selected] ?? (() => {
          const q = controller.positionOf(ui.selected!);
          return q ? [q.x, q.y] : null;
        })();
        if (p) {
          ctx.beginPath();
          ctx.arc(px(p[0]), py(p[1]), 5, 0, Math.PI * 2);
          ctx.fillStyle = "#fff";
          ctx.fill();
          ctx.lineWidth = 2;
          ctx.strokeStyle = "#1c1a10";
          ctx.stroke();
        }
      }
      const v = scene.view();
      // Roughly the ground in view: wider than deep, as the camera looks across it.
      const hw = v.radius * 0.55;
      const hd = v.radius * 0.38;
      ctx.lineWidth = 2.5;
      ctx.strokeStyle = "rgba(255,255,255,0.95)";
      ctx.strokeRect(px(v.x - hw), py(v.y + hd), 2 * hw * sx, 2 * hd * sy);
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  }, []);

  const lookFrom = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const t = controller.terrain();
    const r = e.currentTarget.getBoundingClientRect();
    if (!t || r.width === 0) return;
    const x = ((e.clientX - r.left) / r.width) * t.width;
    const y = (1 - (e.clientY - r.top) / r.height) * t.height;
    controller.view()?.lookAt(x, y);
    useUi.getState().setFollow(false);
  };

  if (!hasWorld) return null;
  const btn = "glass-chip grid h-10 w-10 place-items-center rounded-full";
  return (
    <section aria-label="Map" className="glass shell-fade from-right pointer-events-auto hidden lg:flex items-end gap-2 rounded-[1.75rem] p-2">
      <canvas
        ref={canvasRef}
        width={W * 2}
        height={W * 2}
        style={{ width: W }}
        className="cursor-crosshair rounded-[1.25rem]"
        aria-label="Minimap: click to look at a place"
        role="img"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          lookFrom(e);
        }}
        onPointerMove={(e) => {
          if (e.buttons & 1) lookFrom(e);
        }}
      />
      <div className="flex flex-col gap-1.5">
        <button className={btn} aria-label="Zoom in" title="Zoom in" onClick={() => controller.view()?.zoomBy(0.75)}>
          <Icon name="plus" />
        </button>
        <button className={btn} aria-label="Zoom out" title="Zoom out" onClick={() => controller.view()?.zoomBy(1.33)}>
          <Icon name="minus" />
        </button>
        <button className={btn} aria-label="Whole world" title="Show the whole world" onClick={() => { useUi.getState().setFollow(false); controller.view()?.resetView(); }}>
          <Icon name="target" />
        </button>
      </div>
    </section>
  );
}

function paintGround(t: NonNullable<ReturnType<typeof controller.terrain>>): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = t.width;
  c.height = t.height;
  const ctx = c.getContext("2d")!;
  const img = ctx.createImageData(t.width, t.height);
  for (let y = 0; y < t.height; y++) {
    for (let x = 0; x < t.width; x++) {
      const i = y * t.width + x;
      const [r, g, b] = tileColour(t.tiles[i]!, t.elevation[i] ?? 0, x, y);
      const o = ((t.height - 1 - y) * t.width + x) * 4;
      img.data[o] = r * 255;
      img.data[o + 1] = g * 255;
      img.data[o + 2] = b * 255;
      img.data[o + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  return c;
}
