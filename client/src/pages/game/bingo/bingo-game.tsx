import EventManager from "@lomray/event-manager"
import classNames from "classnames"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import { useTranslation } from "react-i18next"
import { BsCheckLg, BsHourglassSplit, BsXLg } from "react-icons/bs"
import { Link } from "react-router"
import { useContext } from "../../../context"
import {
    BingoCategory,
    BingoPhase,
    BingoPlayer,
    Game,
    GameMode,
} from "../../../entities"
import { Events, NotificationData, PlaySfxData, Sfx } from "../../../events"
import GameService from "../../../services/games.service"
import { getErrorMessage } from "../../../utils"
import { HitPlayer } from "../hit-player"
import AnswerForm from "./answer-form"
import BingoCard, { CategorySymbol } from "./bingo-card"
import { CATEGORIES, CATEGORY_STYLES, RoundTiming } from "./utils"

/** the current time, only updated while necessary */
function useNow(active: boolean): number {
    const [now, setNow] = useState(() => Date.now())

    useEffect(() => {
        if (!active) return
        const id = setInterval(() => setNow(Date.now()), 100)
        return () => clearInterval(id)
    }, [active])

    return now
}

function DiscoBall({ game, spinning }: { game: Game; spinning: boolean }) {
    const bingo = game.bingo!
    const categories = CATEGORIES[game.bingo_difficulty]
    const idx = bingo.category ? categories.indexOf(bingo.category) : -1
    // always turn into the same direction, no matter which category gets selected
    const angle =
        idx >= 0
            ? bingo.round * 1440 - (idx + 0.5) * 72
            : (bingo.round - 1) * 1440

    return (
        <div
            className={classNames("bingo-wheel", { spinning })}
            aria-hidden={true}
        >
            <div
                className="bingo-wheel-disc"
                style={{ transform: `rotate(${angle}deg)` }}
            >
                {categories.map((c, i) => (
                    <span
                        key={c}
                        className="bingo-wheel-symbol"
                        style={{
                            transform: `rotate(${(i + 0.5) * 72}deg) translateY(-2.4rem)`,
                        }}
                    >
                        <CategorySymbol category={c} />
                    </span>
                ))}
            </div>
        </div>
    )
}

export default function BingoGame({
    game,
    timing,
}: {
    game: Game
    timing: RoundTiming | null
}) {
    const { t } = useTranslation()
    const { user, showError } = useContext()
    const gameService = useMemo(() => new GameService(), [])
    const now = useNow(timing !== null)
    const [busy, setBusy] = useState(false)

    const bingo = game.bingo!
    const local = game.mode === GameMode.Local
    const me = game.players.find((p) => p.id === user?.id)
    const dj = game.players.find((p) => p.turn_player)
    const isDj = me !== undefined && (me.turn_player || me.creator)
    const spinning = timing !== null && now < timing.startsAt
    const timeUp = !!timing?.endsAt && now >= timing.endsAt
    const answering = bingo.phase === BingoPhase.Answering
    const revealed = bingo.phase === BingoPhase.Revealed
    const judgeable =
        bingo.category === BingoCategory.Title ||
        bingo.category === BingoCategory.Artist

    const getName = (id: string) =>
        game.players.find((p) => p.id === id)?.name ?? ""
    const needsAnswer = (p: BingoPlayer) =>
        answering &&
        !p.answered &&
        (bingo.tied.length === 0 || bingo.tied.includes(p.id))

    // in local games, everyone plays on the same device one after another
    const active = local
        ? (bingo.players.find(needsAnswer) ??
          bingo.players.find((p) => p.can_mark) ??
          bingo.players.find((p) => p.can_erase) ??
          bingo.players.find((p) => p.id === dj?.id))
        : bingo.players.find((p) => p.id === user?.id)
    const activeId = active?.id
    const playerId = local ? activeId : undefined
    const opponents = bingo.players.filter((p) => p.id !== activeId)
    const missing = bingo.players.filter(needsAnswer)
    const undecided = bingo.players.filter((p) => p.can_mark || p.can_erase)

    const run = async (action: () => Promise<void>) => {
        setBusy(true)
        try {
            await action()
        } catch (e) {
            showError(getErrorMessage(e))
        } finally {
            setBusy(false)
        }
    }

    const submitAnswer = useCallback(
        async (answer: string | null) => {
            try {
                await gameService.bingoAnswer(game.id, answer, playerId)
            } catch (e) {
                showError(getErrorMessage(e))
                throw e
            }
        },
        [game.id, gameService, playerId, showError],
    )

    // everything doesn't fit onto the screen of a phone, so show what's relevant right now
    const stage = useRef<HTMLElement | null>(null)
    const ownCard = useRef<HTMLElement | null>(null)
    const otherCards = useRef<HTMLElement | null>(null)
    const focus = active?.can_mark
        ? "own"
        : active?.can_erase
          ? "others"
          : "stage"

    useEffect(() => {
        const section =
            focus === "own"
                ? ownCard.current
                : focus === "others"
                  ? otherCards.current
                  : stage.current
        section?.scrollIntoView({ behavior: "smooth", block: "nearest" })
    }, [focus, bingo.phase])

    // tell screen reader users what's going on
    const announced = useRef("")
    const announcement =
        bingo.category === null || (answering && spinning)
            ? ""
            : answering
              ? t(`bingoQuestion${bingo.category}`)
              : game.hit !== null
                ? t("bingoRevealedNotification", {
                      title: game.hit.title,
                      artist: game.hit.artist,
                      year: game.hit.year,
                  })
                : ""

    useEffect(() => {
        if (announcement === "" || announced.current === announcement) return
        announced.current = announcement
        EventManager.publish(Events.notification, {
            toast: false,
            text: announcement,
        } satisfies NotificationData)
    }, [announcement])

    const correct = revealed
        ? local
            ? bingo.players.some((p) => p.correct)
            : (active?.correct ?? null)
        : null

    useEffect(() => {
        if (correct === null) return
        EventManager.publish(Events.playSfx, {
            sfx: correct ? Sfx.youScore : Sfx.youFail,
        } satisfies PlaySfxData)
    }, [bingo.round, correct])

    const formatAnswer = (p: BingoPlayer) => {
        if (p.answer === null) return t("bingoNoAnswer")
        switch (bingo.category) {
            case BingoCategory.SoloOrGroup:
                return p.answer === "group" ? t("bingoGroup") : t("bingoSolo")
            case BingoCategory.Before2000:
                return p.answer === "yes"
                    ? t("bingoBefore2000Yes")
                    : t("bingoBefore2000No")
            case BingoCategory.Decade:
                return t("bingoDecade", { decade: p.answer })
            default:
                return p.answer
        }
    }

    const secondsLeft =
        timing?.endsAt && !spinning
            ? Math.max(0, Math.ceil((timing.endsAt - now) / 1000))
            : null

    return (
        <div className="bingo">
            <section
                ref={stage}
                className="panel bingo-stage"
                aria-label={t("bingoRound")}
            >
                <div className="bingo-stage-header">
                    <DiscoBall game={game} spinning={spinning} />
                    <div className="flex-grow-1">
                        <p className="text-body-secondary small mb-1">
                            {t("bingoRoundInfo", {
                                round: bingo.round,
                                player: dj?.name ?? "",
                            })}
                        </p>
                        <h2
                            className={classNames(
                                "h4 mb-0",
                                bingo.category !== null && !spinning
                                    ? `bingo-text-${CATEGORY_STYLES[bingo.category].color}`
                                    : "",
                            )}
                        >
                            {bingo.category === null
                                ? isDj
                                    ? t("bingoYourSpin")
                                    : t("bingoWaitForSpin", {
                                          player: dj?.name ?? "",
                                      })
                                : spinning
                                  ? t("bingoSpinning")
                                  : t(`bingoCategory${bingo.category}`)}
                        </h2>
                        {bingo.category !== null && !spinning ? (
                            <p className="mb-0">
                                {t(`bingoQuestion${bingo.category}`)}
                            </p>
                        ) : null}
                    </div>
                    {secondsLeft !== null ? (
                        <div
                            className={classNames("bingo-timer", {
                                urgent: secondsLeft <= 5,
                            })}
                            role="timer"
                            aria-label={t("bingoSecondsLeft", {
                                count: secondsLeft,
                            })}
                        >
                            {secondsLeft}
                        </div>
                    ) : null}
                </div>

                {timing?.endsAt && !spinning ? (
                    <div className="bingo-progress" aria-hidden={true}>
                        <div
                            style={{
                                width: `${Math.max(0, Math.min(100, ((timing.endsAt - now) / (timing.endsAt - timing.startsAt)) * 100))}%`,
                            }}
                        />
                    </div>
                ) : null}

                {bingo.tied.length > 0 ? (
                    <p className="alert alert-warning py-2 mb-0">
                        {t("bingoTieBreak", {
                            players: bingo.tied.map(getName).join(", "),
                        })}
                    </p>
                ) : null}

                {bingo.phase === BingoPhase.Spinning && isDj ? (
                    <Button
                        size="lg"
                        className="w-100"
                        disabled={busy}
                        onClick={() =>
                            run(() => gameService.bingoSpin(game.id))
                        }
                    >
                        {t("bingoSpin")}
                    </Button>
                ) : null}

                {answering && !spinning ? (
                    active !== undefined && needsAnswer(active) ? (
                        <>
                            {local ? (
                                <p className="alert alert-info py-2 mb-0">
                                    {t("bingoLocalTurn", {
                                        player: getName(active.id),
                                    })}
                                </p>
                            ) : null}
                            <AnswerForm
                                key={`${bingo.round}-${active.id}`}
                                category={bingo.category!}
                                timeUp={timeUp}
                                onSubmit={submitAnswer}
                            />
                        </>
                    ) : (
                        <p className="mb-0" role="status">
                            <BsHourglassSplit aria-hidden={true} />{" "}
                            {t("bingoWaitingForAnswers", {
                                players: missing
                                    .map((p) => getName(p.id))
                                    .join(", "),
                            })}
                        </p>
                    )
                ) : null}

                {revealed && game.hit !== null ? (
                    <>
                        <div className="bingo-solution">
                            <span className="bingo-solution-year">
                                {game.hit.year}
                            </span>
                            <span>
                                <Link
                                    to={`/hits/${game.hit.id}`}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                >
                                    <b>{game.hit.title}</b>
                                </Link>
                                <br />
                                {game.hit.artist}
                                {game.hit.belongs_to !== "" ? (
                                    <span className="text-body-secondary">
                                        {" "}
                                        ({game.hit.belongs_to})
                                    </span>
                                ) : null}
                            </span>
                        </div>

                        {bingo.category === BingoCategory.SoloOrGroup &&
                        me?.creator ? (
                            <div>
                                <p className="mb-2">{t("bingoDecideGroup")}</p>
                                <div className="bingo-choices">
                                    {[false, true].map((group) => (
                                        <Button
                                            key={group.toString()}
                                            variant={
                                                bingo.group === group
                                                    ? "primary"
                                                    : "outline-primary"
                                            }
                                            aria-pressed={bingo.group === group}
                                            disabled={busy}
                                            onClick={() =>
                                                run(() =>
                                                    gameService.bingoJudge(
                                                        game.id,
                                                        { group },
                                                    ),
                                                )
                                            }
                                        >
                                            {group
                                                ? t("bingoGroup")
                                                : t("bingoSolo")}
                                        </Button>
                                    ))}
                                </div>
                            </div>
                        ) : bingo.needs_decision ? (
                            <p className="mb-0" role="status">
                                {t("bingoWaitForDecision")}
                            </p>
                        ) : null}

                        <ul className="bingo-answers">
                            {bingo.players
                                .filter(
                                    (p) =>
                                        bingo.tied.length === 0 ||
                                        bingo.tied.includes(p.id),
                                )
                                .map((p) => (
                                    <li key={p.id}>
                                        {p.correct === null ? (
                                            <BsHourglassSplit
                                                title={t("bingoUndecided")}
                                            />
                                        ) : p.correct ? (
                                            <BsCheckLg
                                                className="text-success"
                                                title={t("bingoCorrect")}
                                            />
                                        ) : (
                                            <BsXLg
                                                className="text-danger"
                                                title={t("bingoWrong")}
                                            />
                                        )}
                                        <span className="flex-grow-1 text-break">
                                            <b>{getName(p.id)}</b>:{" "}
                                            {formatAnswer(p)}
                                        </span>
                                        {judgeable &&
                                        me?.creator &&
                                        p.answer !== null ? (
                                            <Button
                                                size="sm"
                                                variant="outline-secondary"
                                                disabled={busy}
                                                aria-label={t(
                                                    p.correct
                                                        ? "bingoRejectAnswerOf"
                                                        : "bingoAcceptAnswerOf",
                                                    { player: getName(p.id) },
                                                )}
                                                onClick={() =>
                                                    run(() =>
                                                        gameService.bingoJudge(
                                                            game.id,
                                                            {
                                                                answer: {
                                                                    player: p.id,
                                                                    correct:
                                                                        !p.correct,
                                                                },
                                                            },
                                                        ),
                                                    )
                                                }
                                            >
                                                {p.correct
                                                    ? t("bingoReject")
                                                    : t("bingoAccept")}
                                            </Button>
                                        ) : null}
                                    </li>
                                ))}
                        </ul>
                    </>
                ) : null}

                {active?.can_mark ? (
                    <p className="alert alert-success py-2 mb-0" role="status">
                        {local
                            ? t("bingoLocalMark", {
                                  player: getName(active.id),
                              })
                            : t("bingoMark")}
                    </p>
                ) : active?.can_erase ? (
                    <div
                        className="alert alert-success py-2 mb-0"
                        role="status"
                    >
                        <p className="mb-2">
                            {local
                                ? t("bingoLocalErase", {
                                      player: getName(active.id),
                                  })
                                : t("bingoErase")}
                        </p>
                        <Button
                            size="sm"
                            variant="outline-secondary"
                            disabled={busy}
                            onClick={() =>
                                run(() =>
                                    gameService.bingoErase(
                                        game.id,
                                        null,
                                        playerId,
                                    ),
                                )
                            }
                        >
                            {t("bingoDontErase")}
                        </Button>
                    </div>
                ) : null}

                <div className="bingo-controls">
                    <span
                        hidden={bingo.phase === BingoPhase.Spinning || spinning}
                    >
                        <HitPlayer
                            src={
                                bingo.phase === BingoPhase.Spinning || spinning
                                    ? ""
                                    : `/api/games/${game.id}/hit?round=${bingo.round}`
                            }
                            duration={answering ? game.hit_duration : 0}
                            shortcut={t("playOrStopHitShortcut")}
                        />
                    </span>
                    {answering && !spinning && isDj ? (
                        <Button
                            variant="outline-secondary"
                            disabled={busy}
                            onClick={() =>
                                run(() => gameService.bingoSkip(game.id))
                            }
                        >
                            {t("bingoSkip")}
                        </Button>
                    ) : null}
                    {revealed && isDj ? (
                        <Button
                            className="flex-grow-1"
                            variant={
                                undecided.length > 0
                                    ? "outline-primary"
                                    : "primary"
                            }
                            disabled={busy || bingo.needs_decision}
                            onClick={() =>
                                run(() => gameService.bingoNext(game.id))
                            }
                        >
                            {t("bingoNext")}
                        </Button>
                    ) : null}
                </div>
                {revealed && undecided.length > 0 ? (
                    <p className="small text-body-secondary mb-0">
                        {t("bingoWaitingForMarks", {
                            players: undecided
                                .map((p) => getName(p.id))
                                .join(", "),
                        })}
                    </p>
                ) : null}
            </section>

            {active !== undefined ? (
                <section ref={ownCard} className="bingo-own">
                    <h3 className="h5">
                        {local
                            ? t("bingoCardOf", { player: getName(active.id) })
                            : t("bingoYourCard")}
                    </h3>
                    <BingoCard
                        player={active}
                        name={getName(active.id)}
                        isSelectable={
                            active.can_mark
                                ? (c) =>
                                      !c.marked && c.category === bingo.category
                                : undefined
                        }
                        onSelect={(cell) =>
                            run(() =>
                                gameService.bingoMark(game.id, cell, playerId),
                            )
                        }
                    />
                    <ul className="bingo-legend">
                        {CATEGORIES[game.bingo_difficulty].map((c) => (
                            <li key={c}>
                                <span
                                    className={`bingo-legend-color bingo-color-${CATEGORY_STYLES[c].color}`}
                                >
                                    <CategorySymbol category={c} />
                                </span>
                                {t(`bingoCategory${c}`)}
                            </li>
                        ))}
                    </ul>
                </section>
            ) : null}

            {opponents.length > 0 ? (
                <section
                    ref={otherCards}
                    className={classNames("bingo-opponents", {
                        erasing: !active?.can_mark && active?.can_erase,
                    })}
                >
                    <h3 className="h5">{t("bingoOtherCards")}</h3>
                    <div className="bingo-opponents-grid">
                        {opponents.map((p) => (
                            <div key={p.id}>
                                <p className="mb-1 text-truncate">
                                    {answering && p.answered ? (
                                        <BsCheckLg
                                            className="text-success"
                                            title={t("bingoAnswered")}
                                        />
                                    ) : null}{" "}
                                    {getName(p.id)}
                                </p>
                                <BingoCard
                                    player={p}
                                    name={getName(p.id)}
                                    mini
                                    isSelectable={
                                        !active?.can_mark && active?.can_erase
                                            ? (c) => c.marked
                                            : undefined
                                    }
                                    onSelect={(cell) =>
                                        run(() =>
                                            gameService.bingoErase(
                                                game.id,
                                                { player: p.id, cell },
                                                playerId,
                                            ),
                                        )
                                    }
                                />
                            </div>
                        ))}
                    </div>
                </section>
            ) : null}
        </div>
    )
}
