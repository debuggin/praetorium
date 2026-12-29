// The screens a board can be laid out for, in the points a browser has there when the system enlarges nothing. Each has its
// size for both ways it can stand; a widget is not just turned round.
//   Xeneon Edge, 2560 by 720: https://www.corsair.com/us/en/p/monitors/cc-9011306-ww/xeneon-edge-14-5-lcd-touchscreen-cc-9011306-ww
//   its widgets in iCUE: https://www.corsair.com/us/en/explorer/gamer/monitors/how-to-use-xeneon-edge-as-a-dashboard-for-sim-racing/
//   ZenScreen MB169CKZ, 1920 by 1080: https://www.asus.com/us/displays-desktops/monitors/zenscreen/asus-zenscreen-mb169ckz/techspec/
import { LEAST } from './grid.ts'
export type Screen = { name: string; width: number; height: number }
type Size = [width: number, height: number]
type Known = { name: string; short?: string; across: Size; upright: Size; monitor?: true; stands?: true }

const turned = (name: string, w: number, h: number, more: Partial<Known> = {}): Known => ({ name, across: [w, h], upright: [h, w], ...more })
const widget = (size: string, across: Size, upright: Size): Known => ({ name: `Xeneon Edge widget, ${size}`, short: `Widget, ${size}`, across, upright })
export const known: Known[] = [
  turned('Corsair Xeneon Edge', 2560, 720, { monitor: true }),
  widget('Small', [840, 344], [696, 416]),
  widget('Medium', [840, 696], [696, 840]),
  widget('Large', [1688, 696], [696, 1688]),
  widget('Extra large', [2536, 696], [696, 2536]),
  turned('ASUS ZenScreen MB169CKZ', 1920, 1080, { monitor: true }),
  turned('Full HD monitor', 1920, 1080, { monitor: true }),
  turned('Tablet', 1180, 820, { stands: true }),
  turned('Phone', 844, 390, { stands: true }),
]
export const OWN = 'Own size'

/** How much the system enlarges what is on a monitor. The browser there has that many points less. */
export const scales = [1, 1.25, 1.5]
function sized(one: Known, stands: boolean, scale: number): Size {
  const [w, h] = stands ? one.upright : one.across
  return one.monitor ? [Math.round(w / scale), Math.round(h / scale)] : [w, h]
}
/** Which one of the list a screen is, how it stands, and the scale it was chosen with. Its size alone is kept, and says it all. */
function told({ name, width, height }: Screen) {
  const one = known.find((one) => one.name === name)
  for (const stands of [false, true]) for (const scale of scales) {
    if (one && String(sized(one, stands, scale)) === String([width, height])) return { one, stands, scale }
  }
  return null
}
export const upright = (screen: Screen) => told(screen)?.stands ?? screen.height > screen.width
/** Null where the scale changes nothing. */
export const scaleOf = (screen: Screen) => { const is = told(screen); return is?.one.monitor ? is.scale : null }
/** On a screen as narrow as a phone the cards stand one below the other and the board scrolls. With more than five of them
    each twelfth of its height is enough for a card, so that there is room for further ones. */
export const narrowHeight = (cards: number) => (cards > 5 ? 12 * (LEAST[1] + 12) - 12 : 1250)
/** The space between two cards, and the same round all of them. */
export const SPACE = 12
/** The width of the Views menu in a browser on a computer or tablet. */
export const MENU = 58
/** A widget is filled by the board alone: another program frames it. */
export const isWidget = (screen: Screen) => known.some(({ name, short }) => short && name === screen.name)
/** A tablet and a phone show a board in their browser, where praetorium's bar stands over it. On a monitor it has a window of
    its own, and there the bar is only drawn over it for a moment. */
export const hasBar = (screen: Screen) => known.some(({ name, stands }) => stands && name === screen.name)
/** What is seen of a board on that screen at once, with the space round the cards. The browser's menu stands at the
    left, except on an upright phone where it stands below the board. */
export function seenOn(screen: Screen, touch = false): Size {
  const { width, height } = screen
  if (!hasBar(screen)) return [width, height]
  if (width <= 640) return [width, height - 111]
  return [width - (touch && height <= 500 ? 80 : MENU), height - 52]
}
/** The room of the cards: what is seen, less the space round them. */
export const within = (screen: Screen, touch = false): Size =>
  isWidget(screen) ? [screen.width, screen.height] : (seenOn(screen, touch).map((points) => points - 2 * SPACE) as Size)
/** The whole room of the cards. On a screen as narrow as a phone they need more height than is seen, and it scrolls. */
export const roomOn = (screen: Screen, cards = 5): Size => { const [width, height] = within(screen); return [width, !isWidget(screen) && screen.width <= 680 ? narrowHeight(cards) : height] }
/** How large a board laid out for a screen is drawn where there is so much room: whole, and as large as it can be. */
export const drawnAt = ([width, height]: Size, [w, h]: Size) => width && height ? Math.min(w / width, h / height) : 0
/** A screen of the list, standing as the one before it did, or as it mostly stands. */
export function choose(one: Known, before?: Screen | null, scale = 1): Screen {
  const [width, height] = sized(one, before ? upright(before) : !!one.stands, scale)
  return { name: one.name, width, height }
}
/** The same screen, turned. One that is not in the list has its two numbers changed round. */
export function turn(screen: Screen): Screen {
  const is = told(screen)
  const [width, height] = is ? sized(is.one, !is.stands, is.scale) : [screen.height, screen.width]
  return { name: screen.name, width, height }
}
