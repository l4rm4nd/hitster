import natsort from "natsort"
import { ReactNode, useEffect, useMemo, useRef } from "react"
import Form from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { Pack } from "./entities"

interface PackSelectionProps {
    /** the packs to show, not necessarily all of them */
    packs: Pack[]
    selected: string[]
    onChange: (selected: string[]) => void
    disabled?: boolean
}

/** (de)selects all the given packs, and leaves other selected packs alone */
export function SelectAllPacks({
    packs,
    selected,
    onChange,
    disabled = false,
}: PackSelectionProps) {
    const { t } = useTranslation()
    const checkbox = useRef<HTMLInputElement | null>(null)
    const count = packs.filter((pack) => selected.includes(pack.id)).length
    const all = packs.length > 0 && count === packs.length

    useEffect(() => {
        if (checkbox.current !== null)
            checkbox.current.indeterminate = count > 0 && !all
    }, [all, count])

    return (
        <Form.Check
            ref={checkbox}
            type="checkbox"
            id="select-all-packs"
            label={t("selectAll")}
            checked={all}
            disabled={disabled || packs.length === 0}
            onChange={() => {
                const ids = packs.map((pack) => pack.id)

                onChange([
                    ...selected.filter((id) => !ids.includes(id)),
                    ...(all ? [] : ids),
                ])
            }}
        />
    )
}

export function PackList({
    packs,
    selected,
    onChange,
    disabled = false,
    renderActions,
}: PackSelectionProps & { renderActions?: (pack: Pack) => ReactNode }) {
    const { t } = useTranslation()
    const sorter = useMemo(() => natsort(), [])

    return packs.length === 0 ? (
        <p className="my-3">{t("noPacksFound")}</p>
    ) : (
        <ul className="pack-list">
            {packs
                .toSorted((a, b) => sorter(a.name, b.name))
                .map((pack) => (
                    <li key={pack.id}>
                        <Form.Check
                            type="checkbox"
                            id={`pack-${pack.id}`}
                            checked={selected.includes(pack.id)}
                            disabled={disabled}
                            onChange={() =>
                                onChange(
                                    selected.includes(pack.id)
                                        ? selected.filter(
                                              (id) => id !== pack.id,
                                          )
                                        : [...selected, pack.id],
                                )
                            }
                            label={
                                <>
                                    {pack.name}{" "}
                                    <small>
                                        {`(${pack.hits} ${t("hit", { count: pack.hits })})`}
                                    </small>
                                </>
                            }
                        />
                        {renderActions?.(pack)}
                    </li>
                ))}
        </ul>
    )
}
