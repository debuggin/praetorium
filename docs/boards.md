# Boards, second screens and widgets

A board is a page of cards that you put together yourself, for a screen you look at but don't work on. It keeps itself
up to date, and the cards stay where you put them. You make and arrange boards on the machine Praetorium runs
on. Your phone or tablet can show them, but not change them.

In a browser, leave a board by choosing another page in the menu on the left. On an upright phone the menu is at the bottom.

## Make a board

Open **Boards** in the menu. There's one already, with six cards: what's waiting for you, the agents, what's next, today, how
busy the machine is, and which agents keep it busy. To make your own, click **Boards** at the top right and then **New
board**.

On **Today**, the two solid lines show how many tasks you've finished and opened since midnight. Each line matches the
colour of its number. Tap a number to see the tasks it counts. The dashed lines show how the two counts usually grow
over a whole day. Tap a name in the legend to hide that line or bring it back.

Click **Arrange** on a board of your own to change it. Drag a card by its handle to move it and by its corner to resize it, or
use the arrow keys for both. The other cards make room. **Add card** has the cards that aren't on the board yet, and **Done**
saves it. If you've moved something and leave without saving, Praetorium asks first. All of this works with a finger too.

![A card is dragged to another place, and the others make room](images/drag-a-card.gif)

**Auto** arranges the cards for you so that they fill the board. Press it once and each card gets the size its content needs;
press it again and they're all the same size.

![A board is arranged, and Auto fills it](images/arrange.gif)

[Plugins](plugins.md) bring cards of their own, and those are under **Add card** too. Many other things can become a card as
well: wherever you see the pin, on a task, a filtered list or a chart, you can pin it to a board.

## Put pages beside the cards

A board can have whole pages beside its cards, if you have [plugins](plugins.md) that bring some. Click **Arrange**, then
**Pages**, and tap the ones you want. The arrows change their order.

Swipe sideways anywhere on the board, and the next page comes along with your finger. If you let go early, it glides back. Swipe
the other way to get back to the cards. The dots at the lower edge show where you are, and you can tap or click them too. A
list or a chart that scrolls sideways keeps your finger for itself, and while you arrange a board, no page turns.

![A finger swipes from the cards to a plugin's page, taps in it, and swipes back](images/swipe-to-a-page.gif)

Start the swipe a little way in from the edge. On a phone, swiping from the edge often takes you back. On Windows 11 you
can [turn off the left and right edge swipes](#keep-widgets-and-notifications-out-of-the-way).

## Lay it out for another screen

You can also arrange a board for a screen you aren't sitting at. While you're arranging, the button that says **This window**
has a list of screens and widgets with their sizes. Pick one, switch it between Landscape and Portrait, or type in a size
of your own, and the board appears in an outline of that screen. From then on the board looks the same in every
window, only larger or smaller, whatever the browser's zoom is. If you've set one of the monitors in the list to 125% or
150% in its system, pick the same scale here.

## Give it a window of its own

Click **Boards** at the top right, then **Copy command** beside a board. What you copy opens that board in a window of its
own and puts it where you last had that window. Paste it into a terminal, the Run box of Windows, a shortcut, or a program
that can start a command, such as iCUE. It goes to the Praetorium you copied it from, whatever its port and data folder, and
it still works after you rename the board. The button is only there on the machine Praetorium runs on.

In that window you see the cards and nothing else. The bar with **Arrange** and **Boards** is still there when you need it:
swipe down from the upper edge, or drag down from there with the mouse, and it slides in over the cards. Swipe up or tap
beside it and it's gone again. It also goes by itself when you haven't used it for ten seconds.

![A finger draws the bar down over a board, and pushes it up again](images/bar-by-finger.gif)

The button after **Boards** sets **System**, **Light** or **Dark** for your boards and whatever you open from them. The other
pages have a setting of their own, so your boards can be dark while the rest is light.

When the board is dark, drag **Text brightness** to the left to dim the text. Headings and numbers dim most and
quiet labels dim least, so the three shades stay distinct. Drag it all the way right to restore the original shades.
Your browser remembers the setting for each board.

Everything you tap opens in the same window. A task or an agent slides in over the cards. Tap it again on its card, or tap
the cross, and it slides out. A button such as **Tasks** on a card turns the whole board into your tasks, and **Go back** at
the bottom left takes you back to the board. Widgets do the same.

![A tap on an agent opens it over the board, and a second tap closes it](images/details-on-a-board.gif)

You can also type `praetorium board NAME` yourself. If your Praetorium has its data [somewhere else than
usual](settings.md), say where: `praetorium --data FOLDER board NAME`.

On Windows it's a window of Praetorium's own, made for a touch screen beside the one you work at. When you touch it, the
mouse pointer stays where it is and the program you're working in stays in front. Only when you tap a field to type in does
the window take the keyboard, and it gives it back when you're done. It has no frame, and it isn't in the taskbar or in
Alt+Tab. The red cross at the right end of the bar closes it. The other buttons are in the middle, well away from it.

To move that window with a finger, bring the bar down and hold an empty place of it until the window's edges light up. The
window then follows your finger until you let go. To change its size, hold a finger still on the board near an edge or a
corner while the bar is down. That edge lights up and follows. If your computer has several screens, tap **Screens** in the
bar and choose one: the window goes there and fills it. With the mouse you drag the bar by an empty place, and the window's
edges as those of any other window.

![A board goes to another screen with two taps, fills it, and comes back](images/another-screen.gif)

For the keys, click in the window with the mouse first, since a touch leaves the keyboard with the program you're working
in. Win+Shift+Left or Right then moves it to another screen, Win+Up makes it fill the screen, Alt+Space and then M lets you
move it with the arrow keys, and Alt+F4 closes it. If you move, turn or resize its screen in Windows' settings, the window
goes along and covers as much of it as before. While that screen is asleep or unplugged, so that Windows no longer counts it,
the window hides instead of covering another one. It comes back by itself as soon as the screen is there again. Only you move
the window: if Windows or another program puts it somewhere else, it goes back to where you left it. Opening the board a
second time brings back the window you already have. This uses WebView2, which is part of Windows 11. If your Windows 10
doesn't have it, the board opens in a browser and Praetorium says so.

On Linux and macOS, and on a Windows without WebView2, the window is one of Chrome, Edge or Chromium without the browser's
bars.

If Praetorium runs [with Docker](docker.md), a board has the same window on Windows once you've [installed the program
there](docker.md#a-boards-own-window-on-windows) too, and what you copy opens it. Without the program, and on Linux and macOS,
what you copy starts the browser itself, on Windows always Edge, and that window doesn't return to its last place by itself.

## Set up a second touch screen in Windows 11

| Windows setting | What we use for a board |
|---|---|
| [Touch panel](#if-a-tap-lands-on-the-wrong-screen) | Assigned to the screen showing the board |
| [Swipe from the left edge](#keep-widgets-and-notifications-out-of-the-way) | Off |
| [Swipe from the right edge](#keep-widgets-and-notifications-out-of-the-way) | Off |
| [Taskbar](#keep-the-taskbar-off-the-board) | Main screen only |
| [Widgets button](#keep-the-taskbar-off-the-board) | Off |
| [Display layout](#keep-the-mouse-pointer-on-the-main-screen) | Screens meet at one corner |

If you've just plugged in a touch screen such as the Corsair Xeneon Edge, try tapping a task on the board. In
[Praetorium's own window](#give-it-a-window-of-its-own) the mouse pointer stays where you left it. Swipe down from the
top to bring the bar into view.

### If a tap lands on the wrong screen

Windows usually [matches the touch panel to its screen](https://learn.microsoft.com/en-us/windows-hardware/design/component-guidelines/digitizer-display-mapping)
by itself. If a tap on the second screen acts on your main monitor, tell Windows which screen to use.

1. Press **Win+R**, type `MultiDigiMon.exe -touch` and press **Enter**. You can run the same command in PowerShell.
2. A white screen asks you to touch it. Press **Enter** to skip each monitor until the message appears on the touch screen.
3. Tap that screen once with one finger. Finish the prompts, then tap the task again. Its details should open on the board.

You can also start this from **Control Panel > Hardware and Sound > Tablet PC Settings > Setup**. If you picked the
wrong screen, run the command again and choose the right one. There's no single default screen number to restore.

PowerShell can count the saved assignments without showing device names. Only a tap tells you whether the right screen
responds.

```powershell
$panels = 'HKLM:\SOFTWARE\Microsoft\Wisp\Pen\Digimon'
if (Test-Path $panels) { (Get-Item $panels).ValueCount } else { 0 }
```

### Keep Widgets and notifications out of the way

By default, [Windows opens Widgets](https://support.microsoft.com/en-us/windows/hardware/input-devices/touch-gestures-for-windows)
when you swipe in from the left and Notification Center when you swipe in from the right.

To keep those panels closed, go to **Settings > Bluetooth & devices > Touch > Touch screen edge gestures**. Turn off
**Swipe from the left edge of the screen** and **Swipe from the right edge of the screen**. Try both swipes on the
board. These switches apply to your account across all screens. There's no switch here for the upward swipe that opens Start.

If the right edge offers **Click to Do**, use Settings to choose its action. Otherwise you can also use Windows
PowerShell 5.1 or PowerShell 7 without administrator rights. Run the first block before either of the others in the
same session. It reads both switches. `0` means off and `1` means on. A blank means there's no saved value for that edge.

```powershell
$touch = 'HKCU:\Software\Microsoft\Wisp\Touch'
Get-ItemProperty $touch | Select-Object Left_Edgy_Enabled, Right_Edgy_Enabled
```

Run the line for each edge you want to turn off.

```powershell
Set-ItemProperty $touch -Name Left_Edgy_Enabled -Type DWord -Value 0
Set-ItemProperty $touch -Name Right_Edgy_Enabled -Type DWord -Value 0
```

To restore the default behaviour, run the line for each swipe you want back.

```powershell
Set-ItemProperty $touch -Name Left_Edgy_Enabled -Type DWord -Value 1
Set-ItemProperty $touch -Name Right_Edgy_Enabled -Type DWord -Value 1
```

After a PowerShell change, read the switches again, then sign out of Windows and back in to apply the change.
You don't need to restart the PC.

### Keep the taskbar off the board

1. Open **Settings > Personalization > Taskbar**.
2. Under **Taskbar behaviors**, clear **Show my taskbar on all displays** so the taskbar doesn't cover the board.
3. Under **Taskbar items**, turn off **Widgets**.

You can also limit the taskbar to the main screen in PowerShell. Run this command, then sign out of Windows and back in.

```powershell
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Name MMTaskbarEnabled -Type DWord -Value 0
```

### Keep the mouse pointer on the main screen

1. Open **Settings > System > Display** and select **Identify** to see each screen's number.
2. Drag the numbered box for the touch screen diagonally until it meets the main screen's box at just one corner.
3. Select **Apply**. This keeps the mouse pointer from wandering onto the board.

## Put it into another program

Some programs can show a web page as a widget, iCUE on Corsair's Xeneon Edge for example. Go to **Boards**, then **Widget
addresses**, and copy the address of the board that's open, or of one card by itself. These are the ones Praetorium has:

| Address | What it shows |
|---|---|
| `#/widget/…` | the board, without the bar above it |
| `#/card/waiting` | what's waiting for you |
| `#/card/agents` | the agents |
| `#/card/next` | what's next: the tasks that are ready, and those that are assigned |
| `#/card/today` | today |
| `#/card/utilisation` | how busy the machine is |
| `#/card/agent-utilisation` | which agents use the most of it |

The cards of your [plugins](plugins.md) have such an address too, and it's in the same list. These addresses stay the same even
if you rename the board. A card always fills its widget, whatever the size, and a widget is always dark, whatever you've
chosen for your boards.
