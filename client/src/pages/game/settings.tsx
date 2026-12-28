import pickRandom from "pick-random"
import { useEffect, useState } from "react"
import Alert from "react-bootstrap/Alert"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import Modal from "react-bootstrap/Modal"
import Spinner from "react-bootstrap/Spinner"
import { useTranslation } from "react-i18next"
import { BsCheckLg, BsShuffle } from "react-icons/bs"
import { useContext } from "../../context"
import type { Game, Pack } from "../../entities"
import { GameState, GameVariant } from "../../entities"
import { PackList, SelectAllPacks } from "../../pack-list"
import HitService from "../../services/hits.service"
import {
    filterPacks,
    getErrorMessage,
    MAX_NAME_LENGTH,
    saveName,
} from "../../utils"
import { TYPING_DELAY, useAutoSave } from "./use-auto-save"

/** a number that is only passed on if it is valid, but may be anything while typing */
function NumberSetting({
    id,
    label,
    help,
    value,
    min,
    max = 255,
    disabled,
    onChange,
    onDone,
}: {
    id: string
    label: string
    help: string
    value: number
    min: number
    max?: number
    disabled: boolean
    onChange: (value: number) => void
    onDone: () => void
}) {
    const [draft, setDraft] = useState<string>()

    return (
        <Form.Group className="mb-3" controlId={id}>
            <Form.Label>{label}</Form.Label>
            <Form.Control
                type="number"
                inputMode="numeric"
                min={min}
                max={max}
                aria-describedby={`${id}-help`}
                disabled={disabled}
                value={draft ?? value}
                onChange={(e) => {
                    const number = Number(e.currentTarget.value)

                    setDraft(e.currentTarget.value)
                    if (
                        e.currentTarget.value !== "" &&
                        Number.isInteger(number) &&
                        number >= min &&
                        number <= max
                    )
                        onChange(number)
                }}
                onBlur={() => {
                    setDraft(undefined)
                    onDone()
                }}
            />
            <Form.Text id={`${id}-help`}>{help}</Form.Text>
        </Form.Group>
    )
}

/** starts with the current settings of the game, so only render it while it is shown */
export default function GameSettings({
    game,
    editable,
    onHide,
}: {
    game: Game
    editable: boolean
    onHide: () => void
}) {
    const { t } = useTranslation()
    const { showError } = useContext()
    const [goal, setGoal] = useState(game.goal)
    const [startTokens, setStartTokens] = useState(game.start_tokens)
    const [hitDuration, setHitDuration] = useState(game.hit_duration)
    const [variant, setVariant] = useState(game.variant)
    const creatorName = game.players.find((p) => p.creator)?.name ?? ""
    const [initialName] = useState(creatorName)
    const [name, setName] = useState(creatorName)
    const [availablePacks, setAvailablePacks] = useState<Pack[]>([])
    const [packs, setPacks] = useState<string[]>(game.packs)
    const [filter, setFilter] = useState("")
    const [randomPacks, setRandomPacks] = useState(5)
    const visiblePacks = filterPacks(availablePacks, filter)

    const reset = () => {
        setGoal(game.goal)
        setStartTokens(game.start_tokens)
        setHitDuration(game.hit_duration)
        setVariant(game.variant)
        setName(creatorName)
        setPacks(game.packs)
    }

    const { save, flush, state } = useAutoSave(game.id, (e) => {
        showError(getErrorMessage(e))
        reset()
    })

    useEffect(() => {
        let active = true

        void new HitService().getAllPacks().then((available) => {
            if (!active) return
            setAvailablePacks(available)
            // no packs at all means that all of them are used
            setPacks((packs) =>
                packs.length === 0 ? available.map((p) => p.id) : packs,
            )
        })

        return () => {
            active = false
        }
    }, [])

    const changePacks = (packs: string[]) => {
        setPacks(packs)
        // a game needs at least one pack, thus keep the previous ones until another one is selected
        if (packs.length > 0) save({ packs })
    }

    const hide = () => {
        void flush()
        onHide()
    }

    return (
        <Modal show onHide={hide} fullscreen="sm-down" scrollable>
            <Modal.Header closeButton closeLabel={t("close")}>
                <Modal.Title>{t("gameSettings")}</Modal.Title>
            </Modal.Header>
            <Modal.Body>
                {availablePacks.length === 0 ? (
                    <Spinner animation="border" role="status">
                        <span className="visually-hidden">{t("loading")}</span>
                    </Spinner>
                ) : (
                    <Form
                        onSubmit={(e) => {
                            e.preventDefault()
                            void flush()
                        }}
                    >
                        {editable ? (
                            <Form.Group
                                className="mb-3"
                                controlId="game-settings-name"
                            >
                                <Form.Label>{t("yourName")}</Form.Label>
                                <Form.Control
                                    type="text"
                                    autoComplete="nickname"
                                    maxLength={MAX_NAME_LENGTH}
                                    value={name}
                                    onChange={(e) => {
                                        const name = e.currentTarget.value

                                        setName(name)
                                        if (name.trim() !== "")
                                            save(
                                                { creator_name: name.trim() },
                                                TYPING_DELAY,
                                            )
                                    }}
                                    onBlur={() => {
                                        if (name.trim() === "")
                                            setName(creatorName)
                                        // don't remember random names
                                        else if (name !== initialName)
                                            saveName(name)
                                        void flush()
                                    }}
                                />
                            </Form.Group>
                        ) : null}
                        <Form.Group
                            className="mb-3"
                            controlId="game-settings-variant"
                        >
                            <Form.Label>{t("variant")}</Form.Label>
                            <Form.Select
                                value={variant}
                                disabled={!editable}
                                onChange={(e) => {
                                    const variant = e.currentTarget
                                        .value as GameVariant

                                    setVariant(variant)
                                    save({ variant })
                                }}
                            >
                                <option value={GameVariant.Bingo}>
                                    {t("variantBingo")}
                                </option>
                                <option value={GameVariant.Classic}>
                                    {t("variantClassic")}
                                </option>
                            </Form.Select>
                        </Form.Group>
                        {variant === GameVariant.Bingo ? null : (
                            <>
                                <NumberSetting
                                    id="game-settings-goal"
                                    label={t("goal")}
                                    help={t("gameSettingsHitGoal")}
                                    min={1}
                                    value={goal}
                                    disabled={!editable}
                                    onChange={(goal) => {
                                        setGoal(goal)
                                        save({ goal }, TYPING_DELAY)
                                    }}
                                    onDone={flush}
                                />
                                <NumberSetting
                                    id="game-settings-start-tokens"
                                    label={t("startTokens")}
                                    help={t("gameSettingsStartTokens")}
                                    min={0}
                                    value={startTokens}
                                    disabled={!editable}
                                    onChange={(start_tokens) => {
                                        setStartTokens(start_tokens)
                                        save({ start_tokens }, TYPING_DELAY)
                                    }}
                                    onDone={flush}
                                />
                            </>
                        )}
                        <NumberSetting
                            id="game-settings-hit-duration"
                            label={t("hitDuration")}
                            help={t(
                                variant === GameVariant.Bingo
                                    ? "gameSettingsBingoDuration"
                                    : "gameSettingsHitDuration",
                            )}
                            min={1}
                            value={hitDuration}
                            disabled={!editable}
                            onChange={(hit_duration) => {
                                setHitDuration(hit_duration)
                                save({ hit_duration }, TYPING_DELAY)
                            }}
                            onDone={flush}
                        />
                        <hr />
                        <h2 className="h5">
                            {`${t("pack", { count: 2 })} (${packs.length} / ${availablePacks.length})`}
                        </h2>
                        <p>{t("gameSettingsPacks")}</p>
                        {editable ? (
                            <div className="random-packs">
                                <Form.Label htmlFor="game-settings-random">
                                    {t("randomPacksLabel")}
                                </Form.Label>
                                <Form.Control
                                    id="game-settings-random"
                                    type="number"
                                    inputMode="numeric"
                                    min={1}
                                    max={availablePacks.length}
                                    value={randomPacks || ""}
                                    onChange={(e) =>
                                        setRandomPacks(
                                            parseInt(
                                                e.currentTarget.value,
                                                10,
                                            ) || 0,
                                        )
                                    }
                                />
                                <Button
                                    variant="outline-primary"
                                    disabled={
                                        randomPacks < 1 ||
                                        randomPacks > availablePacks.length
                                    }
                                    onClick={() =>
                                        changePacks(
                                            pickRandom(availablePacks, {
                                                count: randomPacks,
                                            }).map((p) => p.id),
                                        )
                                    }
                                >
                                    <BsShuffle aria-hidden={true} />{" "}
                                    {t("select")}
                                </Button>
                            </div>
                        ) : null}
                        <Form.Control
                            type="search"
                            className="mb-2"
                            aria-label={t("searchPacks")}
                            placeholder={t("searchPacks")}
                            autoComplete="off"
                            value={filter}
                            onChange={(e) => setFilter(e.currentTarget.value)}
                        />
                        <SelectAllPacks
                            packs={visiblePacks}
                            selected={packs}
                            onChange={changePacks}
                            disabled={!editable}
                        />
                        <PackList
                            packs={visiblePacks}
                            selected={packs}
                            onChange={changePacks}
                            disabled={!editable}
                        />
                    </Form>
                )}
            </Modal.Body>
            <Modal.Footer className="settings-footer">
                {packs.length === 0 && availablePacks.length > 0 ? (
                    <Alert variant="warning">{t("gameSettingsNoPacks")}</Alert>
                ) : null}
                <span role="status">
                    {game.state !== GameState.Open ? (
                        t("gameAlreadyRunning")
                    ) : !editable ? (
                        t("gameSettingsNotCreator")
                    ) : state === "saving" ? (
                        t("saving")
                    ) : state === "saved" ? (
                        <>
                            <BsCheckLg
                                className="text-success"
                                aria-hidden={true}
                            />{" "}
                            {t("saved")}
                        </>
                    ) : (
                        t("savedAutomatically")
                    )}
                </span>
                <Button onClick={hide}>{t("done")}</Button>
            </Modal.Footer>
        </Modal>
    )
}
