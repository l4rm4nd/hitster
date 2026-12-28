import { Helmet } from "@dr.pogodin/react-helmet"
import EventManager from "@lomray/event-manager"
import {
    bindKeyCombo,
    BrowserKeyComboEvent,
    unbindKeyCombo,
} from "@rwh/keystrokes"
import { detect } from "detect-browser"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { BsGrid3X3GapFill, BsMusicNoteList, BsTrash3Fill } from "react-icons/bs"
import { Link, useLoaderData, useNavigate } from "react-router"
import { useImmer } from "use-immer"
import { useContext } from "../context"
import { Game, GameEvent, GameMode, GameState, GameVariant } from "../entities"
import {
    Events,
    GameCreatedData,
    GameRemovedData,
    JoinedGameData,
} from "../events"
import FA from "../focus-anchor"
import { useModalShown } from "../hooks"
import DeleteGameModal from "../modals/delete-game"
import GameService from "../services/games.service"
import {
    getErrorMessage,
    getSavedName,
    MAX_NAME_LENGTH,
    saveName,
} from "../utils"

/** what to show about the state of a game */
function getStatus(game: Game) {
    if (game.state !== GameState.Open)
        return { label: "running", color: "text-bg-warning" }
    if (game.finished) return { label: "finished", color: "text-bg-secondary" }
    return { label: "open", color: "text-bg-success" }
}

const VARIANTS = [
    {
        value: GameVariant.Bingo,
        icon: BsGrid3X3GapFill,
        title: "variantBingo",
        text: "variantBingoDescription",
    },
    {
        value: GameVariant.Classic,
        icon: BsMusicNoteList,
        title: "variantClassic",
        text: "variantClassicDescription",
    },
]

const MODES = [
    {
        value: GameMode.Public,
        title: "publicGame",
        text: "publicGameDescription",
        shortcut: "publicGameShortcut",
    },
    {
        value: GameMode.Private,
        title: "privateGame",
        text: "privateGameDescription",
        shortcut: "privateGameShortcut",
    },
    {
        value: GameMode.Local,
        title: "localGame",
        text: "localGameDescription",
        shortcut: "localGameShortcut",
    },
]

export default function Lobby() {
    const gameService = useMemo(() => new GameService(), [])
    const { user, showError } = useContext()
    const [variant, setVariant] = useState(GameVariant.Bingo)
    const [name, setName] = useState(getSavedName)
    const [gameId, setGameId] = useState("")
    const loadedGames = useLoaderData() as Game[]
    const navigate = useNavigate()
    const { t } = useTranslation()
    const modalShown = useModalShown()
    const [games, setGames] = useImmer<Game[] | undefined>(undefined)
    const events = useRef(new Map<string, EventSource>())
    const [gameToDelete, setGameToDelete] = useState<string | null>(null)

    const removeGame = useCallback(
        (id: string) => {
            events.current.get(id)?.close()
            events.current.delete(id)
            setGames((g) => g?.filter((gg) => gg.id !== id))
        },
        [setGames],
    )

    const createGame = useCallback(
        async (mode: GameMode) => {
            saveName(name)
            const game = await gameService.create(mode, {
                variant,
                creator_name: name.trim() || undefined,
            })
            EventManager.publish(Events.joinedGame, {
                player: null,
            } satisfies JoinedGameData)
            navigate("/game/" + game.id)
        },
        [gameService, name, navigate, variant],
    )

    const createEventSource = useCallback(
        (id: string) => {
            const es = new EventSource(`/api/games/${id}/events`)

            es.addEventListener("join", (e) => {
                const data = GameEvent.parse(JSON.parse(e.data))
                setGames((g) => {
                    g?.find((gg) => gg.id === id)?.players.push(
                        data.players![0],
                    )
                })
            })

            es.addEventListener("leave", (e) => {
                const data = GameEvent.parse(JSON.parse(e.data))
                setGames((g) => {
                    const ggg = g?.find((gg) => gg.id === id)
                    if (ggg === undefined) return
                    ggg.players.splice(
                        ggg.players.findIndex(
                            (p) => p.id === data.players![0].id,
                        ),
                        1,
                    )
                })
            })

            const handleState = (e: MessageEvent<string>) => {
                const data = GameEvent.parse(JSON.parse(e.data))
                setGames((g) => {
                    const ggg = g?.find((gg) => gg.id === id)
                    if (ggg === undefined || data.state === undefined) return
                    // also sent if somebody leaves a game that is not running
                    if (data.state !== GameState.Open) ggg.finished = false
                    else if (ggg.state !== GameState.Open) ggg.finished = true
                    ggg.state = data.state
                })
            }

            es.addEventListener("change_state", handleState)
            es.addEventListener("bingo", handleState)
            es.addEventListener("delete", () => removeGame(id))

            es.addEventListener("rename", (e) => {
                const data = GameEvent.parse(JSON.parse(e.data))
                setGames((g) => {
                    const player = g
                        ?.find((gg) => gg.id === id)
                        ?.players.find((p) => p.id === data.players![0].id)
                    if (player) player.name = data.players![0].name
                })
            })

            es.addEventListener("update", (e) => {
                const data = GameEvent.parse(JSON.parse(e.data))
                setGames((g) => {
                    const ggg = g?.find((gg) => gg.id === id)
                    if (ggg === undefined) return
                    if (data.settings?.variant)
                        ggg.variant = data.settings.variant

                    const creator = ggg.players.find((p) => p.creator)
                    if (creator && data.settings?.creator_name)
                        creator.name = data.settings.creator_name
                })
            })
            events.current.set(id, es)
        },
        [removeGame, setGames],
    )

    useEffect(() => {
        const handleNewPublicGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                createGame(GameMode.Public)
            },
        }

        const handleNewPrivateGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                createGame(GameMode.Private)
            },
        }

        const handleNewLocalGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                createGame(GameMode.Local)
            },
        }

        if (!modalShown) {
            bindKeyCombo("alt + shift + u", handleNewPublicGame)
            bindKeyCombo("alt + shift + r", handleNewPrivateGame)
            bindKeyCombo("alt + shift + l", handleNewLocalGame)
        }

        if (!games) {
            setGames(loadedGames)
            loadedGames.forEach((g) => createEventSource(g.id))
        }

        const unsubscribeGameCreated = EventManager.subscribe(
            Events.gameCreated,
            (e: GameCreatedData) => {
                setGames([...games!, e.game])
                createEventSource(e.game.id)
            },
        )

        const unsubscribeGameRemoved = EventManager.subscribe(
            Events.gameRemoved,
            (e: GameRemovedData) => removeGame(e.game),
        )

        return () => {
            unbindKeyCombo("alt + shift + u", handleNewPublicGame)
            unbindKeyCombo("alt + shift + r", handleNewPrivateGame)
            unbindKeyCombo("alt + shift + l", handleNewLocalGame)
            unsubscribeGameCreated()
            unsubscribeGameRemoved()
        }
    }, [
        createGame,
        loadedGames,
        modalShown,
        setGames,
        games,
        events,
        createEventSource,
        removeGame,
    ])

    useEffect(() => {
        const sources = events.current

        return () => {
            sources.forEach((es) => es.close())
            sources.clear()
        }
    }, [events])

    return (
        <>
            <Helmet>
                <title>{t("gameLobby")} - Hitster</title>
            </Helmet>
            <FA>
                <h1 className="h3">{t("gameLobby")}</h1>
            </FA>
            <section className="panel">
                <h2 className="h5">{t("createNewGame")}</h2>
                <fieldset className="variant-list">
                    <legend className="visually-hidden">{t("variant")}</legend>
                    {VARIANTS.map(({ value, icon: Icon, title, text }) => (
                        <div key={value}>
                            <input
                                type="radio"
                                className="btn-check"
                                name="variant"
                                id={`variant-${value}`}
                                checked={variant === value}
                                onChange={() => setVariant(value)}
                            />
                            <label
                                className="btn btn-outline-primary"
                                htmlFor={`variant-${value}`}
                            >
                                <Icon size="1.75em" aria-hidden={true} />
                                <span>
                                    <b>{t(title)}</b>
                                    <br />
                                    <small>{t(text)}</small>
                                </span>
                            </label>
                        </div>
                    ))}
                </fieldset>
                <Form.Group className="mb-3" controlId="lobby-name">
                    <Form.Label>{t("yourName")}</Form.Label>
                    <Form.Control
                        type="text"
                        placeholder={user?.name}
                        autoComplete="nickname"
                        maxLength={MAX_NAME_LENGTH}
                        value={name}
                        onChange={(e) => setName(e.currentTarget.value)}
                    />
                </Form.Group>
                <div className="mode-list">
                    {MODES.map(({ value, title, text, shortcut }) => (
                        <Button
                            key={value}
                            disabled={user === null}
                            onClick={() => createGame(value)}
                            aria-keyshortcuts={t(shortcut)}
                            aria-label={
                                detect()?.name === "firefox"
                                    ? `${t(shortcut)} ${t(title)}`
                                    : undefined
                            }
                        >
                            {t(title)}
                            <small>{t(text)}</small>
                        </Button>
                    ))}
                </div>
            </section>
            <section className="panel">
                <h2 className="h5">{t("joinWithId")}</h2>
                <Form
                    className="d-flex gap-2"
                    onSubmit={async (e) => {
                        e.preventDefault()
                        const id = gameId.trim()
                        const game = await gameService.get(id)

                        if (game === undefined) showError(t("gameNotFound"))
                        else navigate("/game/" + game.id)
                    }}
                >
                    <Form.Control
                        aria-label={t("gameId")}
                        placeholder={t("gameId")}
                        autoCapitalize="none"
                        autoComplete="off"
                        autoCorrect="off"
                        spellCheck={false}
                        value={gameId}
                        onChange={(e) =>
                            setGameId(
                                e.currentTarget.value.replace(
                                    /[^a-zA-Z0-9]/g,
                                    "",
                                ),
                            )
                        }
                    />
                    <Button type="submit" disabled={gameId === ""}>
                        {t("open")}
                    </Button>
                </Form>
            </section>
            <section className="panel">
                <h2 className="h5">{t("openGames")}</h2>
                {games?.length ? (
                    <ul className="game-list">
                        {games.map((game) => (
                            <li key={`game-${game.id}`}>
                                <Link to={"/game/" + game.id}>
                                    <span className="flex-grow-1">
                                        <b>
                                            {game.players.find((p) => p.creator)
                                                ?.name ?? game.id}
                                        </b>
                                        <br />
                                        <small className="text-body-secondary">
                                            {game.id} ·{" "}
                                            {game.variant === GameVariant.Bingo
                                                ? t("variantBingo")
                                                : t("variantClassic")}{" "}
                                            · {t(game.mode)} ·{" "}
                                            {game.players.length}{" "}
                                            {t("player", {
                                                count: game.players.length,
                                            })}
                                        </small>
                                    </span>
                                    <span
                                        className={`badge ${getStatus(game).color}`}
                                    >
                                        {t(getStatus(game).label)}
                                    </span>
                                </Link>
                                {game.players.some(
                                    (p) => p.creator && p.id === user?.id,
                                ) ? (
                                    <Button
                                        variant="outline-danger"
                                        aria-label={`${t("deleteGame")}: ${game.id}`}
                                        title={t("deleteGame")}
                                        onClick={() => setGameToDelete(game.id)}
                                    >
                                        <BsTrash3Fill aria-hidden={true} />
                                    </Button>
                                ) : null}
                            </li>
                        ))}
                    </ul>
                ) : (
                    <p className="text-body-secondary mb-0">{t("noGames")}</p>
                )}
            </section>
            {gameToDelete !== null ? (
                <DeleteGameModal
                    onHide={async (yes) => {
                        setGameToDelete(null)
                        if (!yes) return
                        try {
                            await gameService.delete(gameToDelete)
                            removeGame(gameToDelete)
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                />
            ) : null}
        </>
    )
}
