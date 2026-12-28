// The screens a board can be laid out for, in the points a browser has there when the system enlarges nothing. Each has its
// size for both ways it can stand; a widget is not just turned round.
//   Xeneon Edge, 2560 by 720: https://www.corsair.com/us/en/p/monitors/cc-9011306-ww/xeneon-edge-14-5-lcd-touchscreen-cc-9011306-ww
//   its widgets in iCUE: https://www.corsair.com/us/en/explorer/gamer/monitors/how-to-use-xeneon-edge-as-a-dashboard-for-sim-racing/
//   ZenScreen MB169CKZ, 1920 by 1080: https://www.asus.com/us/displays-desktops/monitors/zenscreen/asus-zenscreen-mb169ckz/techspec/
export type Screen = { name: string; width: number; height: number }
type Size = [width: number, height: number]
type Known = { name: string; short?: string; across: Size; upright: Size; stands?: true }

const turned = (name: string, w: number, h: number, stands?: true): Known => ({ name, across: [w, h], upright: [h, w], stands })
const widget = (size: string, across: Size, upright: Size): Known => ({ name: `Xeneon Edge widget, ${size}`, short: `Widget, ${size}`, across, upright })
export const known: Known[] = [
  turned('Corsair Xeneon Edge', 2560, 720),
  widget('Small', [840, 344], [696, 416]),
  widget('Medium', [840, 696], [696, 840]),
  widget('Large', [1688, 696], [696, 1688]),
  widget('Extra large', [2536, 696], [696, 2536]),
  turned('ASUS ZenScreen MB169CKZ', 1920, 1080),
  turned('Full HD monitor', 1920, 1080),
  turned('Tablet', 1180, 820, true),
  turned('Phone', 844, 390, true),
]

const is = (screen: Screen, [w, h]: Size) => screen.width === w && screen.height === h
export function upright(screen: Screen) {
  const one = known.find(({ name }) => name === screen.name)
  return one ? is(screen, one.upright) : screen.height > screen.width
}
/** A widget is filled by the board alone. On a whole screen officina's bar stands over it, and there is a margin. */
export const isWidget = (screen: Screen) => known.some(({ name, short }) => short && name === screen.name)
export const roomOn = (screen: Screen): Size => isWidget(screen) ? [screen.width, screen.height] : [screen.width - 28, screen.height - 66]
/** A screen of the list, standing as the one before it did, or as it mostly stands. */
export function choose(one: Known, before?: Screen | null): Screen {
  const [width, height] = (before ? upright(before) : one.stands) ? one.upright : one.across
  return { name: one.name, width, height }
}
/** The same screen, turned. One that is not in the list has its two numbers changed round. */
export function turn(screen: Screen): Screen {
  const one = known.find(({ name }) => name === screen.name)
  const [width, height] = one ? (upright(screen) ? one.across : one.upright) : [screen.height, screen.width]
  return { name: screen.name, width, height }
}
