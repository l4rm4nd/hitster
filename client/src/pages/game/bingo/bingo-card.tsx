import classNames from "classnames"
import { useTranslation } from "react-i18next"
import { BsXLg } from "react-icons/bs"
import type { BingoCategory, BingoPlayer } from "../../../entities"
import { CARD_SIZE, CATEGORY_STYLES, getWinningCells } from "./utils"

export function CategorySymbol({ category }: { category: BingoCategory }) {
    const { symbol: Symbol } = CATEGORY_STYLES[category]

    return typeof Symbol === "string" ? (
        <span aria-hidden={true}>{Symbol}</span>
    ) : (
        <Symbol aria-hidden={true} />
    )
}

export default function BingoCard({
    player,
    name,
    mini,
    isSelectable,
    onSelect,
}: {
    player: BingoPlayer
    name: string
    mini?: boolean
    isSelectable?: (cell: BingoPlayer["cells"][number]) => boolean
    onSelect?: (cell: number) => void
}) {
    const { t } = useTranslation()
    const winning = getWinningCells(player)
    const selecting = isSelectable !== undefined

    return (
        <div
            className={classNames("bingo-card", {
                "bingo-card-mini": mini && !selecting,
                "bingo-card-selecting": selecting,
            })}
            role="group"
            aria-label={t("bingoCardOf", { player: name })}
        >
            {player.cells.map((cell, i) => {
                const selectable = isSelectable?.(cell) ?? false
                const label = t(
                    cell.marked ? "bingoBoxMarked" : "bingoBoxEmpty",
                    {
                        row: Math.floor(i / CARD_SIZE) + 1,
                        column: (i % CARD_SIZE) + 1,
                        category: t(`bingoCategory${cell.category}`),
                    },
                )
                const className = classNames(
                    "bingo-cell",
                    `bingo-color-${CATEGORY_STYLES[cell.category].color}`,
                    {
                        marked: cell.marked,
                        winning: winning.has(i),
                        latest: player.last_mark === i,
                    },
                )
                const content = (
                    <>
                        <CategorySymbol category={cell.category} />
                        {cell.marked ? (
                            <BsXLg className="bingo-cross" aria-hidden={true} />
                        ) : null}
                    </>
                )

                return selectable ? (
                    <button
                        key={i}
                        type="button"
                        className={className}
                        aria-label={label}
                        onClick={() => onSelect?.(i)}
                    >
                        {content}
                    </button>
                ) : (
                    <div
                        key={i}
                        role="img"
                        className={className}
                        aria-label={label}
                    >
                        {content}
                    </div>
                )
            })}
        </div>
    )
}
