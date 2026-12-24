import { memo, useEffect, useRef } from "react";
import type { CSSProperties } from "react";
import type { Monitor } from "../verbinding";
import { useBeeldstroom } from "./regie";

/** Het lopende beeld van een monitor. */
export const LiveBeeld = memo(function LiveBeeld({ monitor, className, alt = "", style }: { monitor: Monitor; className?: string; alt?: string; style?: CSSProperties }) {
  const stroom = useBeeldstroom();
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = ref.current;
    // ondoorzichtig en los van de rest van de pagina: dat scheelt een beeld vertraging
    const vlak = canvas?.getContext("2d", { alpha: false, desynchronized: true });
    if (!canvas || !vlak) return;
    return stroom.volg(monitor, (beeld) => {
      if (canvas.width !== beeld.width || canvas.height !== beeld.height) {
        canvas.width = beeld.width;
        canvas.height = beeld.height;
      }
      vlak.drawImage(beeld, 0, 0);
    });
  }, [stroom, monitor]);
  return <canvas ref={ref} width={1280} height={720} className={`live-beeld${className ? ` ${className}` : ""}`} style={style} role="img" aria-label={alt || undefined} aria-hidden={alt ? undefined : true} />;
});
