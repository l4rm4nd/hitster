import { useEffect, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { BingoCategory } from "../../../entities"

const FIRST_DECADE = 1900

function getDecades(): string[] {
    const count = Math.floor((new Date().getFullYear() - FIRST_DECADE) / 10) + 1

    return Array.from({ length: count }, (_, i) =>
        (FIRST_DECADE + i * 10).toString(),
    )
}

/**
 * Enter an answer for the given category.
 * Needs to get a new key for every round and player to start over with an empty answer.
 */
export default function AnswerForm({
    category,
    timeUp,
    onSubmit,
}: {
    category: BingoCategory
    timeUp: boolean
    onSubmit: (answer: string | null) => Promise<void>
}) {
    const { t } = useTranslation()
    const [answer, setAnswer] = useState("")
    const [submitting, setSubmitting] = useState(false)
    const submitted = useRef(false)

    const isYear = [
        BingoCategory.Within4Years,
        BingoCategory.Within3Years,
        BingoCategory.Within2Years,
        BingoCategory.ExactYear,
    ].includes(category)
    const valid = isYear ? /^\d{4}$/.test(answer) : answer.trim() !== ""

    const submit = async (value: string | null) => {
        if (submitted.current) return
        submitted.current = true
        setSubmitting(true)
        try {
            await onSubmit(value)
        } catch {
            // allow to try again, the error is shown by the parent
            submitted.current = false
            setSubmitting(false)
        }
    }

    useEffect(() => {
        // don't waste an answer just because nobody hit the submit button in time
        if (timeUp && valid && !submitted.current) {
            submitted.current = true
            onSubmit(answer).catch(() => {})
        }
    }, [answer, onSubmit, timeUp, valid])

    const choices =
        category === BingoCategory.SoloOrGroup
            ? [
                  { value: "solo", label: t("bingoSolo") },
                  { value: "group", label: t("bingoGroup") },
              ]
            : category === BingoCategory.Before2000
              ? [
                    { value: "yes", label: t("bingoBefore2000Yes") },
                    { value: "no", label: t("bingoBefore2000No") },
                ]
              : category === BingoCategory.Decade
                ? getDecades().map((d) => ({
                      value: d,
                      label: t("bingoDecade", { decade: d }),
                  }))
                : null

    return (
        <Form
            className="bingo-answer"
            onSubmit={(e) => {
                e.preventDefault()
                if (valid) submit(answer.trim())
            }}
        >
            {choices !== null ? (
                <fieldset disabled={submitting || timeUp}>
                    <legend className="visually-hidden">
                        {t(`bingoQuestion${category}`)}
                    </legend>
                    <div
                        className={
                            choices.length > 2
                                ? "bingo-choices bingo-choices-many"
                                : "bingo-choices"
                        }
                    >
                        {choices.map((c) => (
                            <div key={c.value}>
                                <input
                                    type="radio"
                                    className="btn-check"
                                    name="bingo-answer"
                                    id={`bingo-answer-${c.value}`}
                                    value={c.value}
                                    checked={answer === c.value}
                                    onChange={() => setAnswer(c.value)}
                                />
                                <label
                                    className="btn btn-outline-primary"
                                    htmlFor={`bingo-answer-${c.value}`}
                                >
                                    {c.label}
                                </label>
                            </div>
                        ))}
                    </div>
                </fieldset>
            ) : (
                <Form.Control
                    size="lg"
                    type="text"
                    className={isYear ? "bingo-year" : ""}
                    aria-label={t(`bingoQuestion${category}`)}
                    placeholder={
                        isYear
                            ? t("bingoYearPlaceholder")
                            : category === BingoCategory.Title
                              ? t("title")
                              : t("artist")
                    }
                    inputMode={isYear ? "numeric" : "text"}
                    maxLength={isYear ? 4 : 200}
                    autoComplete="off"
                    autoCorrect="off"
                    spellCheck={false}
                    enterKeyHint="send"
                    disabled={submitting || timeUp}
                    value={answer}
                    onChange={(e) =>
                        setAnswer(
                            isYear
                                ? e.currentTarget.value.replace(/\D/g, "")
                                : e.currentTarget.value,
                        )
                    }
                />
            )}
            <div className="d-flex gap-2">
                <Button
                    type="submit"
                    size="lg"
                    className="flex-grow-1"
                    disabled={!valid || submitting || timeUp}
                >
                    {t("bingoSubmitAnswer")}
                </Button>
                <Button
                    size="lg"
                    variant="outline-secondary"
                    disabled={submitting || timeUp}
                    onClick={() => submit(null)}
                >
                    {t("bingoPass")}
                </Button>
            </div>
        </Form>
    )
}
