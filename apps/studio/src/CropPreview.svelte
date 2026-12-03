<script lang="ts">
  type Rectangle = { x: number; y: number; width: number; height: number };
  let {
    source,
    name,
    width,
    height,
    crop,
    disabled,
    onchange,
    aspect = null,
  } = $props<{
    aspect?: [number, number] | null;
    source: string;
    name: string;
    width: number;
    height: number;
    crop: Rectangle;
    disabled: boolean;
    onchange: (crop: Rectangle) => void;
  }>();
  let anchor = $state<{
    x: number;
    y: number;
    pointer: number;
    previous: Rectangle;
  } | null>(null);
  $effect(() => {
    if (disabled) anchor = null;
  });
  function point(event: PointerEvent, svg: SVGSVGElement) {
    const value = svg.createSVGPoint();
    value.x = event.clientX;
    value.y = event.clientY;
    const matrix = svg.getScreenCTM();
    if (!matrix) return null;
    const local = value.matrixTransform(matrix.inverse());
    return { x: Math.round(local.x), y: Math.round(local.y) };
  }
  function start(event: PointerEvent) {
    if (disabled || !event.isPrimary || event.button !== 0) return;
    const svg = event.currentTarget as SVGSVGElement,
      local = point(event, svg);
    if (
      !local ||
      local.x < 0 ||
      local.y < 0 ||
      local.x >= width ||
      local.y >= height
    )
      return;
    event.preventDefault();
    svg.setPointerCapture(event.pointerId);
    anchor = { ...local, pointer: event.pointerId, previous: { ...crop } };
    if (!aspect) onchange({ x: local.x, y: local.y, width: 1, height: 1 });
  }
  function move(event: PointerEvent) {
    if (disabled || !anchor || anchor.pointer !== event.pointerId) return;
    const local = point(event, event.currentTarget as SVGSVGElement);
    if (!local) return;
    const x = Math.max(0, Math.min(width, local.x)),
      y = Math.max(0, Math.min(height, local.y));
    if (aspect) {
      const directionX = x < anchor.x ? -1 : 1,
        directionY = y < anchor.y ? -1 : 1;
      const availableX = directionX < 0 ? anchor.x : width - anchor.x;
      const availableY = directionY < 0 ? anchor.y : height - anchor.y;
      const limit = Math.floor(
        Math.min(availableX / aspect[0], availableY / aspect[1]),
      );
      if (limit < 1) return;
      const units = Math.max(
        1,
        Math.min(
          limit,
          Math.round(
            Math.max(
              Math.abs(x - anchor.x) / aspect[0],
              Math.abs(y - anchor.y) / aspect[1],
            ),
          ),
        ),
      );
      const cropWidth = units * aspect[0],
        cropHeight = units * aspect[1];
      onchange({
        x: directionX < 0 ? anchor.x - cropWidth : anchor.x,
        y: directionY < 0 ? anchor.y - cropHeight : anchor.y,
        width: cropWidth,
        height: cropHeight,
      });
      return;
    }
    onchange({
      x: Math.min(anchor.x, x),
      y: Math.min(anchor.y, y),
      width: Math.max(1, Math.abs(anchor.x - x)),
      height: Math.max(1, Math.abs(anchor.y - y)),
    });
  }
  function end(event: PointerEvent) {
    if (anchor?.pointer === event.pointerId) {
      move(event);
      anchor = null;
    }
  }
  function cancel(event: PointerEvent) {
    if (anchor?.pointer === event.pointerId) {
      onchange(anchor.previous);
      anchor = null;
    }
  }
</script>

<svg
  class="crop-overlay"
  viewBox={`0 0 ${width} ${height}`}
  role="img"
  aria-label={`Crop preview of ${name}. ${crop.width} by ${crop.height} pixels at ${crop.x}, ${crop.y}.`}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={cancel}
>
  <image href={source} {width} {height} preserveAspectRatio="none" />
  <defs>
    <mask id="crop-mask">
      <rect width="100%" height="100%" fill="white" /><rect
        x={crop.x}
        y={crop.y}
        width={crop.width}
        height={crop.height}
        fill="black"
      />
    </mask>
  </defs>
  <rect width="100%" height="100%" fill="#0009" mask="url(#crop-mask)" />
  <rect
    x={crop.x}
    y={crop.y}
    width={crop.width}
    height={crop.height}
    fill="none"
    stroke="white"
    stroke-width="1.5"
    vector-effect="non-scaling-stroke"
  />
  <path
    d={`M${crop.x + crop.width / 3} ${crop.y}v${crop.height}M${crop.x + (crop.width * 2) / 3} ${crop.y}v${crop.height}M${crop.x} ${crop.y + crop.height / 3}h${crop.width}M${crop.x} ${crop.y + (crop.height * 2) / 3}h${crop.width}`}
    stroke="#fff8"
    stroke-width=".5"
    vector-effect="non-scaling-stroke"
  />
</svg>
