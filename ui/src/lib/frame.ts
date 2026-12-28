// Where to look so that something is seen: the one place that works out what part of a picture is free and how near one
// can go. The buttons lie over its lower left corner and the small map over its lower right one.

export type Area = { x: number; y: number; w: number; h: number }
/** The corner of the picture that is seen, and how many points of the screen one of the picture takes. */
export type Eye = { x: number; y: number; k: number }
export type Size = { w: number; h: number }

export const BUTTONS = { w: 280, h: 48 }
export const MAP = { w: 220, h: 140 }

/** Whether the picture has room for the small map. */
export const hasMap = ({ w, h }: Size) => w > 2 * MAP.w && h > 2 * MAP.h

/** The free parts of the picture on the screen. With the small map there are two: beside it, and above it. */
export function free(size: Size, map: boolean): Area[] {
  const { w, h } = size
  const above = { x: 0, y: 0, w, h: h - BUTTONS.h }
  return map && hasMap(size) ? [{ ...above, w: w - MAP.w }, { ...above, h: h - MAP.h }] : [above]
}

/** The box around all of these. */
export function around(boxes: Area[]): Area {
  const [x, y] = [Math.min(...boxes.map((box) => box.x)), Math.min(...boxes.map((box) => box.y))]
  return { x, y, w: Math.max(...boxes.map((box) => box.x + box.w)) - x, h: Math.max(...boxes.map((box) => box.y + box.h)) - y }
}

/** The eye that sees all of a box in a free part, in its middle and as near as fits, but no nearer than `most`. */
export function frame(box: Area, parts: Area[], margin: { x: number; y: number }, most: number): Eye {
  const near = (part: Area) => Math.min(most, Math.max(20, part.w - 2 * margin.x) / Math.max(1, box.w), Math.max(20, part.h - 2 * margin.y) / Math.max(1, box.h))
  const part = parts.reduce((best, one) => (near(one) > near(best) ? one : best))
  const k = near(part)
  return { k, x: box.x + box.w / 2 - (part.x + part.w / 2) / k, y: box.y + box.h / 2 - (part.y + part.h / 2) / k }
}

/** Where a box of the picture stands on the screen. */
export const onScreen = (box: Area, eye: Eye): Area => ({ x: (box.x - eye.x) * eye.k, y: (box.y - eye.y) * eye.k, w: box.w * eye.k, h: box.h * eye.k })

/** Whether a box is seen whole in a free part, with some room around it. */
export function sees(box: Area, eye: Eye, parts: Area[], room = 12) {
  const { x, y, w, h } = onScreen(box, eye)
  return parts.some((part) => x >= part.x + room && y >= part.y + room && x + w <= part.x + part.w - room && y + h <= part.y + part.h - room)
}
