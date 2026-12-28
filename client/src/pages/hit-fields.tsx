import natsort from "natsort"
import { useMemo } from "react"
import Form from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { FullHit, Pack } from "../entities"
import { RE_YOUTUBE } from "../utils"

/** the form fields to create or edit a hit */
export default function HitFields({
    hit,
    onChange,
    youtubeUrl,
    onYoutubeUrlChange,
    packs,
}: {
    hit: FullHit
    onChange: (update: (hit: FullHit) => void) => void
    youtubeUrl: string
    onYoutubeUrlChange: (url: string) => void
    packs: Pack[]
}) {
    const { t } = useTranslation()
    const sorter = useMemo(() => natsort(), [])
    const isUrlInvalid = youtubeUrl !== "" && !RE_YOUTUBE.test(youtubeUrl)

    return (
        <div className="hit-fields">
            <Form.Group controlId="hit-title">
                <Form.Label>{t("title")}</Form.Label>
                <Form.Control
                    type="text"
                    value={hit.title}
                    onChange={(e) => {
                        const title = e.currentTarget.value
                        onChange((h) => {
                            h.title = title
                        })
                    }}
                />
            </Form.Group>
            <Form.Group controlId="hit-artist">
                <Form.Label>{t("artist")}</Form.Label>
                <Form.Control
                    type="text"
                    value={hit.artist}
                    onChange={(e) => {
                        const artist = e.currentTarget.value
                        onChange((h) => {
                            h.artist = artist
                        })
                    }}
                />
            </Form.Group>
            <Form.Group controlId="hit-year">
                <Form.Label>{t("year")}</Form.Label>
                <Form.Control
                    type="number"
                    inputMode="numeric"
                    min={1}
                    value={hit.year || ""}
                    onChange={(e) => {
                        const year = parseInt(e.currentTarget.value, 10) || 0
                        onChange((h) => {
                            h.year = year
                        })
                    }}
                />
            </Form.Group>
            <Form.Group controlId="hit-belongs-to">
                <Form.Label>{t("belongsTo")}</Form.Label>
                <Form.Control
                    type="text"
                    value={hit.belongs_to}
                    onChange={(e) => {
                        const belongsTo = e.currentTarget.value
                        onChange((h) => {
                            h.belongs_to = belongsTo
                        })
                    }}
                />
            </Form.Group>
            <Form.Group controlId="hit-youtube-url">
                <Form.Label>{t("youtubeUrl")}</Form.Label>
                <Form.Control
                    type="url"
                    placeholder="https://www.youtube.com/watch?v=…"
                    isInvalid={isUrlInvalid}
                    aria-describedby={
                        isUrlInvalid ? "error-invalid-url" : undefined
                    }
                    value={youtubeUrl}
                    onChange={(e) => {
                        const url = e.currentTarget.value
                        const match = RE_YOUTUBE.exec(url)

                        onYoutubeUrlChange(url)
                        if (match !== null)
                            onChange((h) => {
                                h.yt_id = match[1]
                            })
                    }}
                />
                <Form.Control.Feedback type="invalid" id="error-invalid-url">
                    {t("youtubeUrlInvalid")}
                </Form.Control.Feedback>
            </Form.Group>
            <Form.Group controlId="hit-playback-offset">
                <Form.Label>{t("playbackOffset")}</Form.Label>
                <Form.Control
                    type="number"
                    inputMode="numeric"
                    min={0}
                    value={hit.playback_offset}
                    onChange={(e) => {
                        const offset = parseInt(e.currentTarget.value, 10) || 0
                        onChange((h) => {
                            h.playback_offset = offset
                        })
                    }}
                />
            </Form.Group>
            <fieldset>
                <legend>{t("pack", { count: 2 })}</legend>
                <div className="pack-checkboxes">
                    {packs
                        .toSorted((a, b) => sorter(a.name, b.name))
                        .map((p) => (
                            <Form.Check
                                type="checkbox"
                                label={p.name}
                                id={`pack-${p.id}`}
                                key={p.id}
                                checked={hit.packs.includes(p.id)}
                                onChange={() =>
                                    onChange((h) => {
                                        if (h.packs.includes(p.id))
                                            h.packs.splice(
                                                h.packs.indexOf(p.id),
                                                1,
                                            )
                                        else h.packs.push(p.id)
                                    })
                                }
                            />
                        ))}
                </div>
            </fieldset>
        </div>
    )
}
