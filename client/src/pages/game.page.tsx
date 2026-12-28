import { Helmet } from "@dr.pogodin/react-helmet"
import EventManager from "@lomray/event-manager"
import {
    bindKeyCombo,
    BrowserKeyComboEvent,
    unbindKeyCombo,
} from "@rwh/keystrokes"
import deepcopy from "deep-copy"
import { detect } from "detect-browser"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import ButtonGroup from "react-bootstrap/ButtonGroup"
import Dropdown from "react-bootstrap/Dropdown"
import DropdownButton from "react-bootstrap/DropdownButton"
import Form from "react-bootstrap/Form"
import { Trans, useTranslation } from "react-i18next"
import {
    BsGearFill,
    BsPencilFill,
    BsPersonPlusFill,
    BsShareFill,
    BsTrash3Fill,
} from "react-icons/bs"
import { Link, useLoaderData, useNavigate } from "react-router"
import { titleCase } from "title-case"
import { useImmer } from "use-immer"
import { useContext } from "../context"
import {
    Game as GameEntity,
    GameEvent,
    GameMode,
    GameState,
    GameVariant,
    Hit,
    Player,
    PlayerState,
} from "../entities"
import {
    ClaimedHitData,
    Events,
    GameEndedData,
    GameStartedData,
    GuessedData,
    HitRevealedData,
    JoinedGameData,
    LeftGameData,
    NotificationData,
    ScoredData,
    SkippedHitData,
    TokenReceivedData,
} from "../events"
import FA from "../focus-anchor"
import { useModalShown } from "../hooks"
import DeleteGameModal from "../modals/delete-game"
import ReportHitIssueModal from "../modals/report-hit-issue"
import GameService from "../services/games.service"
import {
    getErrorMessage,
    getSavedName,
    MAX_NAME_LENGTH,
    saveName,
} from "../utils"
import AddLocalPlayerScreen from "./game/add-local-player"
import BingoGame from "./game/bingo/bingo-game"
import { getRoundTiming } from "./game/bingo/utils"
import GameEndScreen from "./game/end-screen"
import { HitPlayer } from "./game/hit-player"
import HitsView from "./game/hits-view"
import LeaveGameQuestion from "./game/leave-game-question"
import RenamePlayerScreen from "./game/rename-player"
import GameSettings from "./game/settings"
import SlotSelector from "./game/slot-selector"

async function shareGame(onCopied: () => void) {
    const url = window.location.href

    if (navigator.share) {
        // rejects if the user closes the dialog
        await navigator.share({ title: "Hitster", url }).catch(() => {})
    } else if (navigator.clipboard) {
        await navigator.clipboard.writeText(url)
        onCopied()
    }
}

export default function Game() {
    const gameService = useMemo(() => new GameService(), [])
    const { user, showError } = useContext()
    const [game, setGame] = useImmer(useLoaderData() as GameEntity)
    const [timing, setTiming] = useState(() =>
        getRoundTiming(game.bingo, game.hit_duration, null),
    )
    const [hitSrc, setHitSrc] = useImmer("")
    const [showHits, setShowHits] = useImmer<boolean[]>([])
    const [gameEndedState, setGameEndedState] = useImmer<GameEntity | null>(
        null,
    )
    const [showSettings, setShowSettings] = useImmer<boolean>(false)
    const [showAddPlayer, setShowAddPlayer] = useImmer(false)
    const [showRename, setShowRename] = useState(false)
    const [showDelete, setShowDelete] = useState(false)
    const [name, setName] = useState(getSavedName)
    const [showReportIssueModal, setShowReportIssueModal] = useImmer(false)
    const navigate = useNavigate()
    const { t } = useTranslation()
    const [winner, setWinner] = useImmer<Player | null>(null)
    const modalShown = useModalShown()
    const isBingo = game.variant === GameVariant.Bingo
    const me = game.players.find((p) => p.id === user?.id)
    const isRunning = game.state !== GameState.Open
    const [showLeaveGameQuestion, setShowLeaveGameQuestion] = useImmer(false)

    const joinOrLeaveGame = useCallback(async () => {
        if (game.players.some((p) => p.id === user?.id))
            if (game.state === "Open") await gameService.leave(game.id)
            else setShowLeaveGameQuestion(true)
        else if (game.state === "Open" && game.mode !== GameMode.Local) {
            try {
                await gameService.join(game.id, name)
                saveName(name)
            } catch (e) {
                showError(getErrorMessage(e))
            }
        }
    }, [
        game.id,
        game.mode,
        game.players,
        game.state,
        gameService,
        name,
        setShowLeaveGameQuestion,
        showError,
        user,
    ])

    const startOrStopGame = useCallback(async () => {
        if (game.state === GameState.Open) {
            try {
                await gameService.start(game.id)
            } catch (e) {
                showError(
                    (
                        e as {
                            message: string
                            status: number
                        }
                    ).message,
                )
            }
        } else {
            await gameService.stop(game.id)
        }
    }, [game.id, game.state, gameService, showError])

    const canSkip = useCallback(() => {
        return (
            user !== null &&
            ((game.mode === GameMode.Local &&
                game.players.find((p) => p.turn_player)?.state ===
                    PlayerState.Guessing) ||
                (game.mode !== GameMode.Local &&
                    game.players.find((p) => p.id === user.id)?.state ===
                        PlayerState.Guessing)) &&
            (game.players.find((p) => p.turn_player)?.tokens ?? 0) > 0
        )
    }, [game.mode, game.players, user])

    const canClaim = (p?: Player) => {
        return p && p.tokens >= 3
    }

    const skipHit = useCallback(
        async () =>
            await gameService.skip(
                game.id,
                game.mode === GameMode.Local
                    ? game.players.find((p) => p.turn_player)?.id
                    : undefined,
            ),
        [game.id, game.mode, game.players, gameService],
    )

    const canStartOrStopGame = useCallback((): boolean => {
        return (
            game.players.find((p) => p.id === user?.id)?.creator === true &&
            // bingo can also be played alone
            game.players.length >= (isBingo ? 1 : 2)
        )
    }, [game.players, isBingo, user])

    const hitDuration = useRef(game.hit_duration)

    useEffect(() => {
        hitDuration.current = game.hit_duration
    }, [game.hit_duration])

    useEffect(() => {
        const eventSource = new EventSource(`/api/games/${game.id}/events`)
        let connected = false

        const handleDeleted = () => {
            EventManager.publish(Events.notification, {
                text: t("gameDeleted"),
            } satisfies NotificationData)
            navigate("/")
        }

        // Phones suspend pages as soon as the screen turns off, and thus miss events
        const resync = async () => {
            // null if the server cannot be reached right now
            const current = await gameService.get(game.id).catch(() => null)

            if (current === null) return
            if (current === undefined) {
                // local games are also hidden if the session needs to be refreshed
                if (game.mode !== GameMode.Local) handleDeleted()
                return
            }

            setGame(current)
            setTiming((timing) =>
                getRoundTiming(current.bingo, current.hit_duration, timing),
            )
        }

        const handleVisibilityChange = () => {
            if (document.visibilityState === "visible") resync()
        }

        document.addEventListener("visibilitychange", handleVisibilityChange)

        eventSource.addEventListener("open", () => {
            if (connected) resync()
            connected = true
        })

        eventSource.addEventListener("bingo", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))

            setTiming((timing) =>
                getRoundTiming(ge.bingo, hitDuration.current, timing),
            )
            setGame((g) => {
                g.state = ge.state ?? g.state
                g.players = ge.players ?? g.players
                g.hit = ge.hit ?? null
                g.bingo = ge.bingo ?? null

                if (ge.winner !== undefined) {
                    EventManager.publish(Events.gameEnded, {
                        game: deepcopy(g),
                        winner: ge.winner,
                    } satisfies GameEndedData)
                }

                if (g.state === GameState.Open) g.bingo = null
            })
        })

        eventSource.addEventListener("change_state", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))

            setTiming((timing) =>
                getRoundTiming(ge.bingo, hitDuration.current, timing),
            )

            if (ge.bingo !== undefined) {
                setHitSrc("")
            } else if (ge.state === GameState.Guessing) {
                setHitSrc(`/api/games/${game.id}/hit?key=${Math.random()}`)
            } else if (ge.state === GameState.Open) {
                setHitSrc("")
            } else if (ge.state === GameState.Confirming) {
                EventManager.publish(Events.scored, {
                    winner: ge.last_scored?.id ?? null,
                    players: deepcopy(ge.players ?? []),
                    game_mode: game.mode,
                } satisfies ScoredData)
            }

            if (ge.hit && ge.bingo === undefined)
                EventManager.publish(Events.hitRevealed, {
                    hit: ge.hit,
                    player: ge.last_scored ?? null,
                } satisfies HitRevealedData)

            setGame((g) => {
                if (ge.state === GameState.Open) {
                    if (ge.winner !== undefined)
                        g.players[
                            g.players.findIndex(
                                (p) => p.id === ge.winner?.id,
                            ) as number
                        ] = ge.winner
                    // also sent if somebody leaves a game that is not running
                    if (g.state !== GameState.Open)
                        EventManager.publish(Events.gameEnded, {
                            game: deepcopy(g),
                            winner: ge.winner ?? null,
                        } satisfies GameEndedData)
                } else if (ge.state === GameState.Guessing) {
                    if (g.state === GameState.Open) {
                        EventManager.publish(Events.gameStarted, {
                            game_id: g.id,
                        } satisfies GameStartedData)
                    } else if (
                        g.state === GameState.Confirming &&
                        g.variant === GameVariant.Classic
                    ) {
                        const turn_player = g.players.find((p) => p.turn_player)

                        if (
                            turn_player?.tokens !==
                            (ge.players ?? []).find(
                                (p) => p.id === turn_player?.id,
                            )?.tokens
                        ) {
                            EventManager.publish(Events.tokenReceived, {
                                player: turn_player as Player,
                                game_mode: g.mode,
                            } satisfies TokenReceivedData)
                        }
                    }
                }

                g.last_scored = ge.last_scored ?? null
                g.state = ge.state as GameState
                g.hit = ge.hit ?? null
                g.bingo = ge.bingo ?? null

                if (ge.players !== undefined) g.players = ge.players
            })
        })

        eventSource.addEventListener("join", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            EventManager.publish(Events.joinedGame, {
                player: (ge.players as Player[])[0],
            } satisfies JoinedGameData)
            setGame((g) => {
                g.players.push((ge.players as Player[])[0])
            })
        })

        eventSource.addEventListener("delete", handleDeleted)

        eventSource.addEventListener("rename", (e) => {
            const renamed = GameEvent.parse(JSON.parse(e.data)).players?.[0]
            setGame((g) => {
                const player = g.players.find((p) => p.id === renamed?.id)
                if (player && renamed) player.name = renamed.name
            })
        })

        eventSource.addEventListener("leave", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            EventManager.publish(Events.leftGame, {
                player: (ge.players as Player[])[0],
            } satisfies LeftGameData)
            setGame((g) => {
                g.players.splice(
                    g.players.findIndex(
                        (p) => p.id === (ge.players as Player[])[0].id,
                    ),
                    1,
                )

                if (g.players.filter((p) => !p.virtual).length === 0)
                    navigate("/")
            })
        })

        eventSource.addEventListener("guess", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            setGame((g) => {
                ge.players?.forEach((pe) => {
                    const idx = g.players.findIndex((p) => p.id === pe.id)
                    g.players[idx] = pe
                })
            })

            if (ge.players !== undefined) {
                EventManager.publish(Events.guessed, {
                    player: ge.players[0],
                } satisfies GuessedData)
            }
        })

        eventSource.addEventListener("skip", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            EventManager.publish(Events.skippedHit, {
                player: (ge.players as Player[])[0],
                hit: ge.hit as Hit,
            } satisfies SkippedHitData)
            setGame((g) => {
                ge.players?.forEach((pe) => {
                    const idx = g.players.findIndex((p) => p.id === pe.id)
                    g.players[idx] = pe
                })
            })

            setHitSrc(`/api/games/${game.id}/hit?key=${Math.random()}`)
        })

        eventSource.addEventListener("claim", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            EventManager.publish(Events.claimedHit, {
                player: (ge.players as Player[])[0],
                hit: ge.hit as Hit,
                game_mode: game.mode,
            } satisfies ClaimedHitData)
            setGame((g) => {
                ge.players?.forEach((pe) => {
                    const idx = g.players.findIndex((p) => p.id === pe.id)
                    g.players[idx] = pe
                })
            })
        })

        eventSource.addEventListener("update", (e) => {
            const ge = GameEvent.parse(JSON.parse(e.data))
            setGame((g) => {
                if (ge.settings !== undefined) {
                    g.hit_duration = ge.settings.hit_duration ?? g.hit_duration
                    g.start_tokens = ge.settings.start_tokens ?? g.start_tokens
                    g.goal = ge.settings.goal ?? g.goal
                    g.packs = ge.settings.packs ?? g.packs
                    g.variant = ge.settings.variant ?? g.variant

                    const creator = g.players.find((p) => p.creator)
                    if (creator && ge.settings.creator_name)
                        creator.name = ge.settings.creator_name
                }
            })
        })

        const unsubscribeGameEnded = EventManager.subscribe(
            Events.gameEnded,
            (e: GameEndedData) => {
                setGameEndedState(e.game)
                setWinner(e.winner)
            },
        )

        if (game.state !== GameState.Open && !isBingo)
            setHitSrc(`/api/games/${game.id}/hit?key=${Math.random()}`)

        return () => {
            document.removeEventListener(
                "visibilitychange",
                handleVisibilityChange,
            )
            eventSource.close()
            unsubscribeGameEnded()
        }

        // this is by way no good practice, please don't do this at home kids
        // we're waiting for useEffectEvent to become stable
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [navigate, setGame, setGameEndedState, setHitSrc, setWinner])

    useEffect(() => {
        setShowHits(Array.from({ length: game.players.length }, () => false))
    }, [game.players, setShowHits])

    // register keystrokes
    useEffect(() => {
        const handleJoinGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                joinOrLeaveGame()
            },
        }
        const handleLeaveGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                joinOrLeaveGame()
            },
        }
        const handleStartOrStopGame = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                if (canStartOrStopGame()) startOrStopGame()
            },
        }
        const handleShowSettings = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                setShowSettings(true)
            },
        }
        const handleSkipHit = {
            onPressed: (e: BrowserKeyComboEvent) => {
                e.finalKeyEvent.preventDefault()
                if (canSkip()) skipHit()
            },
        }

        if (!modalShown) {
            if (game.players.some((p) => p.id === user?.id))
                bindKeyCombo("alt + shift + q", handleLeaveGame)
            else bindKeyCombo("alt + shift + j", handleJoinGame)

            bindKeyCombo("alt + shift + s", handleStartOrStopGame)
            bindKeyCombo("alt + shift + i", handleSkipHit)
            bindKeyCombo("alt + shift + e", handleShowSettings)
        }

        return () => {
            unbindKeyCombo("alt + shift + j", handleJoinGame)
            unbindKeyCombo("alt + shift + q", handleLeaveGame)
            unbindKeyCombo("alt + shift + e", handleShowSettings)
            unbindKeyCombo("alt + shift + s", handleStartOrStopGame)
            unbindKeyCombo("alt + shift + i", handleSkipHit)
        }
    }, [
        canSkip,
        canStartOrStopGame,
        game.state,
        game.players,
        joinOrLeaveGame,
        modalShown,
        setShowSettings,
        skipHit,
        startOrStopGame,
        user,
    ])

    return (
        <>
            <Helmet>
                <title>
                    {game.id.toString() +
                        " - " +
                        t("game", { count: 1 }) +
                        " - Hitster"}
                </title>
            </Helmet>
            <div className="game-header">
                <FA>
                    <h1 className="h3 mb-0">
                        {isBingo ? t("variantBingo") : t("variantClassic")}
                    </h1>
                </FA>
                <p className="text-body-secondary mb-0">
                    {t("gameId")}: <code>{game.id}</code> · {t(game.mode)} ·{" "}
                    {isRunning ? t("running") : t("open")}
                </p>
            </div>
            <LeaveGameQuestion
                show={showLeaveGameQuestion}
                onHide={(yes: boolean) => {
                    if (yes) (async () => await gameService.leave(game.id))()
                    setShowLeaveGameQuestion(false)
                }}
            />
            <div
                className="game-actions"
                role="group"
                aria-label={t("gameActions")}
            >
                {me === undefined ? (
                    <Form
                        className="join-form"
                        onSubmit={(e) => {
                            e.preventDefault()
                            joinOrLeaveGame()
                        }}
                    >
                        {!isRunning && game.mode !== GameMode.Local ? (
                            <Form.Group controlId="join-name">
                                <Form.Label>{t("yourName")}</Form.Label>
                                <Form.Control
                                    type="text"
                                    size="lg"
                                    placeholder={user?.name}
                                    autoComplete="nickname"
                                    maxLength={MAX_NAME_LENGTH}
                                    value={name}
                                    onChange={(e) =>
                                        setName(e.currentTarget.value)
                                    }
                                />
                            </Form.Group>
                        ) : null}
                        <Button
                            type="submit"
                            size="lg"
                            disabled={isRunning || game.mode === GameMode.Local}
                            aria-keyshortcuts={t("joinGameShortcut")}
                        >
                            {isRunning
                                ? t("gameAlreadyRunning")
                                : t("joinGame")}
                        </Button>
                    </Form>
                ) : null}
                {me?.creator && !isRunning ? (
                    <Button
                        size="lg"
                        disabled={!canStartOrStopGame()}
                        onClick={startOrStopGame}
                        aria-keyshortcuts={
                            canStartOrStopGame() ? t("startGameShortcut") : ""
                        }
                        aria-label={
                            detect()?.name === "firefox" && canStartOrStopGame()
                                ? `${t("startGameShortcut")} ${t("startGame")}`
                                : undefined
                        }
                    >
                        {canStartOrStopGame()
                            ? t("startGame")
                            : t("startGameNotEnoughPlayers")}
                    </Button>
                ) : null}
                <Button
                    variant="outline-secondary"
                    aria-expanded={false}
                    aria-keyshortcuts={t("gameSettingsShortcut")}
                    aria-label={
                        detect()?.name === "firefox"
                            ? `${t("gameSettingsShortcut")} ${t("gameSettings")}`
                            : undefined
                    }
                    onClick={() => setShowSettings(true)}
                >
                    <BsGearFill aria-hidden={true} /> {t("settings")}
                </Button>
                {game.mode !== GameMode.Local && !isRunning ? (
                    <Button
                        variant="outline-secondary"
                        onClick={() =>
                            shareGame(() =>
                                EventManager.publish(Events.notification, {
                                    text: t("linkCopied"),
                                } satisfies NotificationData),
                            )
                        }
                    >
                        <BsShareFill aria-hidden={true} /> {t("invitePlayers")}
                    </Button>
                ) : null}
                {game.mode === GameMode.Local && !isRunning ? (
                    <Button
                        variant="outline-secondary"
                        aria-expanded="false"
                        onClick={() => setShowAddPlayer(true)}
                    >
                        <BsPersonPlusFill aria-hidden={true} /> {t("addPlayer")}
                    </Button>
                ) : null}
                {me?.creator && isRunning ? (
                    <Button
                        variant="outline-secondary"
                        onClick={startOrStopGame}
                        aria-keyshortcuts={t("stopGameShortcut")}
                        aria-label={
                            detect()?.name === "firefox"
                                ? `${t("stopGameShortcut")} ${t("stopGame")}`
                                : undefined
                        }
                    >
                        {t("stopGame")}
                    </Button>
                ) : null}
                {me !== undefined ? (
                    <Button
                        variant="outline-danger"
                        onClick={joinOrLeaveGame}
                        aria-keyshortcuts={t("leaveGameShortcut")}
                    >
                        {t("leaveGame")}
                    </Button>
                ) : null}
                {me?.creator && !isRunning ? (
                    <Button
                        variant="outline-danger"
                        onClick={() => setShowDelete(true)}
                    >
                        <BsTrash3Fill aria-hidden={true} /> {t("deleteGame")}
                    </Button>
                ) : null}
            </div>
            {showSettings ? (
                <GameSettings
                    game={game}
                    editable={!isRunning && me?.creator === true}
                    onHide={() => setShowSettings(false)}
                />
            ) : null}
            {showDelete ? (
                <DeleteGameModal
                    onHide={async (yes) => {
                        setShowDelete(false)
                        if (!yes) return
                        try {
                            await gameService.delete(game.id)
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                />
            ) : null}
            {showRename && me !== undefined ? (
                <RenamePlayerScreen
                    gameId={game.id}
                    currentName={me.name}
                    onHide={(newName) => {
                        // used again if the player leaves and joins
                        if (newName !== undefined) setName(newName)
                        setShowRename(false)
                    }}
                />
            ) : null}
            {showAddPlayer ? (
                <AddLocalPlayerScreen
                    show={showAddPlayer}
                    onHide={() => setShowAddPlayer(false)}
                    game={game}
                />
            ) : (
                ""
            )}
            {isBingo && game.bingo !== null ? (
                <BingoGame game={game} timing={timing} />
            ) : null}
            {!isBingo && isRunning ? (
                <section className="panel">
                    <h2 className="h4">{t("hitHeading")}</h2>
                    <p>
                        {game.hit === null ? (
                            t("hitUnknown")
                        ) : game.hit?.belongs_to === "" ? (
                            <Trans
                                i18nKey="hitRevealed"
                                values={{
                                    title: game.hit.title,
                                    artist: game.hit.artist,
                                    year: game.hit.year,
                                    player: titleCase(
                                        game.last_scored?.name ?? t("noone"),
                                    ),
                                }}
                                components={[
                                    <b />,
                                    <Link
                                        to={`/hits/${game.hit.id}`}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                    >
                                        <b />
                                    </Link>,
                                    <b />,
                                    <b />,
                                ]}
                                shouldUnescape={true}
                                tOptions={{
                                    interpolation: { escapeValue: true },
                                }}
                            />
                        ) : (
                            <Trans
                                i18nKey="hitRevealedBelonging"
                                values={{
                                    title: game.hit.title,
                                    artist: game.hit.artist,
                                    year: game.hit.year,
                                    belongs_to: game.hit.belongs_to,
                                    player: titleCase(
                                        game.last_scored?.name ?? t("noone"),
                                    ),
                                }}
                                components={[
                                    <b />,
                                    <Link
                                        to={`/hits/${game.hit.id}`}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                    >
                                        <b />
                                    </Link>,
                                    <b />,
                                    <b />,
                                    <b />,
                                ]}
                                shouldUnescape={true}
                                tOptions={{
                                    interpolation: { escapeValue: true },
                                }}
                            />
                        )}
                    </p>
                    <div className="game-actions">
                        <HitPlayer
                            src={hitSrc}
                            duration={
                                game.state === GameState.Confirming
                                    ? 0
                                    : game.hit_duration
                            }
                            shortcut={t("playOrStopHitShortcut")}
                        />
                        {canSkip() ? (
                            <Button
                                variant="outline-secondary"
                                aria-keyshortcuts={t("skipHitShortcut")}
                                aria-label={
                                    detect()?.name === "firefox"
                                        ? `${t("skipHitShortcut")} ${t("skipHit")}`
                                        : undefined
                                }
                                onClick={skipHit}
                            >
                                {t("skipHit")}
                            </Button>
                        ) : null}
                        {game.mode !== GameMode.Local ? (
                            canClaim(me) ? (
                                <Button
                                    variant="outline-secondary"
                                    onClick={async () =>
                                        await gameService.claim(
                                            game.id,
                                            undefined,
                                        )
                                    }
                                >
                                    {t("claimHit")}
                                </Button>
                            ) : null
                        ) : game.players.some((p) => canClaim(p)) ? (
                            <DropdownButton
                                as={ButtonGroup}
                                variant="outline-secondary"
                                title={t("claimHit")}
                            >
                                {game.players.map((p) => (
                                    <Dropdown.Item
                                        as="button"
                                        eventKey={p.id}
                                        key={p.id}
                                        disabled={!canClaim(p)}
                                        onClick={async () =>
                                            await gameService.claim(
                                                game.id,
                                                p.id,
                                            )
                                        }
                                    >
                                        {p.name}
                                    </Dropdown.Item>
                                ))}
                            </DropdownButton>
                        ) : null}
                    </div>
                    <SlotSelector game={game} />
                </section>
            ) : null}
            <section className="panel">
                <h2 className="h5">
                    {t("player", { count: 2 })} ({game.players.length})
                </h2>
                <ul className="player-list">
                    {game.players.map((p, i) => (
                        <li
                            key={`player-${p.id}`}
                            className={p.turn_player ? "turn-player" : ""}
                        >
                            <span className="player-name">
                                {p.name}
                                {p.creator ? (
                                    <span className="text-body-secondary">
                                        {" "}
                                        ({t("creator")})
                                    </span>
                                ) : null}
                            </span>
                            {me?.id === p.id ? (
                                <Button
                                    size="sm"
                                    variant="outline-secondary"
                                    onClick={() => setShowRename(true)}
                                >
                                    <BsPencilFill
                                        aria-hidden={true}
                                        className="me-2"
                                    />
                                    {t("changeName")}
                                </Button>
                            ) : null}
                            {!isBingo && isRunning ? (
                                <>
                                    <span className="player-tokens">
                                        {p.tokens}{" "}
                                        {t("token", { count: p.tokens })}
                                    </span>
                                    <Button
                                        size="sm"
                                        variant="outline-primary"
                                        disabled={p.hits.length === 0}
                                        aria-expanded="false"
                                        onClick={() =>
                                            setShowHits((h) => {
                                                h[i] = true
                                            })
                                        }
                                    >
                                        {`${t("hit", { count: 2 })}: ${p.hits.length} / ${game.goal}`}
                                    </Button>
                                    <HitsView
                                        show={showHits[i]}
                                        onHide={() =>
                                            setShowHits((h) => {
                                                h[i] = false
                                            })
                                        }
                                        player={p}
                                        gameId={game.id}
                                    />
                                </>
                            ) : null}
                            {me?.creator && me.id !== p.id ? (
                                <Button
                                    size="sm"
                                    variant="outline-danger"
                                    aria-label={`${t("kick")}: ${p.name}`}
                                    onClick={async () =>
                                        await gameService.kickPlayer(
                                            game.id,
                                            p.id,
                                        )
                                    }
                                >
                                    {t("kick")}
                                </Button>
                            ) : null}
                        </li>
                    ))}
                </ul>
                {!isRunning ? (
                    <p className="text-body-secondary mb-0 mt-3">
                        {t(
                            isBingo
                                ? "variantBingoDescription"
                                : "variantClassicDescription",
                        )}
                    </p>
                ) : null}
            </section>
            {user?.permissions.write_issues &&
            game.state !== GameState.Open &&
            game.hit !== null ? (
                <>
                    <Button
                        className="me-2"
                        onClick={() => setShowReportIssueModal(true)}
                    >
                        {t("reportIssue")}
                    </Button>
                    <ReportHitIssueModal
                        show={showReportIssueModal}
                        hitId={game.hit.id}
                        onHide={() => setShowReportIssueModal(false)}
                    />
                </>
            ) : (
                ""
            )}
            {gameEndedState !== null ? (
                <GameEndScreen
                    game={gameEndedState}
                    show={true}
                    winner={winner}
                    onHide={() => {
                        setGameEndedState(null)
                        setWinner(null)
                    }}
                />
            ) : (
                ""
            )}
        </>
    )
}
