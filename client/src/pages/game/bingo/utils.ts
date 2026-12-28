import type { IconType } from "react-icons"
import {
    BsCalendar3,
    BsCalendarCheck,
    BsMicFill,
    BsMusicNoteBeamed,
} from "react-icons/bs"
import {
    Bingo,
    BingoCategory,
    BingoPhase,
    BingoPlayer,
} from "../../../entities"

export const CARD_SIZE = 5
/** time in ms the disco ball spins before the music starts, needs to match the server */
export const SPIN_DURATION = 2000

export interface CategoryStyle {
    /** index of the color, see the bingo section in index.css */
    color: number
    /** what to show on the boxes, either an icon or a short text */
    symbol: IconType | string
}

export const CATEGORY_STYLES: Record<BingoCategory, CategoryStyle> = {
    [BingoCategory.Title]: { color: 1, symbol: BsMusicNoteBeamed },
    [BingoCategory.ExactYear]: { color: 2, symbol: BsCalendarCheck },
    [BingoCategory.Artist]: { color: 3, symbol: BsMicFill },
    [BingoCategory.Decade]: { color: 4, symbol: BsCalendar3 },
    [BingoCategory.Within3Years]: { color: 5, symbol: "±3" },
}

/** in the order of their colors, which is also the order on the disco ball */
export const CATEGORIES: BingoCategory[] = [
    BingoCategory.Title,
    BingoCategory.ExactYear,
    BingoCategory.Artist,
    BingoCategory.Decade,
    BingoCategory.Within3Years,
]

const LINES: number[][] = [
    ...Array.from({ length: CARD_SIZE }, (_, row) =>
        Array.from({ length: CARD_SIZE }, (_, i) => row * CARD_SIZE + i),
    ),
    ...Array.from({ length: CARD_SIZE }, (_, col) =>
        Array.from({ length: CARD_SIZE }, (_, i) => i * CARD_SIZE + col),
    ),
    Array.from({ length: CARD_SIZE }, (_, i) => i * CARD_SIZE + i),
    Array.from({ length: CARD_SIZE }, (_, i) => (i + 1) * (CARD_SIZE - 1)),
]

/** all boxes that are part of a completed line */
export function getWinningCells(player: BingoPlayer): Set<number> {
    return new Set(
        LINES.filter((l) => l.every((c) => player.cells[c].marked)).flat(),
    )
}

export interface RoundTiming {
    round: number
    /** the disco ball stops and the music starts */
    startsAt: number
    /** null if there is no time limit */
    endsAt: number | null
}

/** convert the remaining time into absolute timestamps, using the clock of this device */
export function getRoundTiming(
    bingo: Bingo | null | undefined,
    hitDuration: number,
    previous: RoundTiming | null,
): RoundTiming | null {
    if (!bingo || bingo.phase !== BingoPhase.Answering) return null
    // don't let varying network delays interrupt the music
    if (previous?.round === bingo.round) return previous

    const now = Date.now()

    return bingo.time_left === null
        ? { round: bingo.round, startsAt: now + SPIN_DURATION, endsAt: null }
        : {
              round: bingo.round,
              startsAt: now + bingo.time_left - hitDuration * 1000,
              endsAt: now + bingo.time_left,
          }
}
