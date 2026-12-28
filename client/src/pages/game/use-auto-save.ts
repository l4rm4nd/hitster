import { useCallback, useEffect, useRef, useState } from "react"
import type { GameSettings } from "../../entities"
import GameService from "../../services/games.service"

/** how long to wait for further input before saving text and numbers */
export const TYPING_DELAY = 600

export type SaveState = "idle" | "saving" | "saved"

/**
 * Saves changed game settings one after another, so that a slow request can't overwrite newer changes.
 * Changes that are made while saving are combined into the next request.
 */
export function useAutoSave(gameId: string, onError: (error: unknown) => void) {
    const [state, setState] = useState<SaveState>("idle")
    const pending = useRef<GameSettings>({})
    const running = useRef(false)
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
    const handleError = useRef(onError)

    useEffect(() => {
        handleError.current = onError
    }, [onError])

    const flush = useCallback(async () => {
        clearTimeout(timer.current)
        if (running.current || Object.keys(pending.current).length === 0) return

        const service = new GameService()
        let failed = false

        running.current = true
        while (Object.keys(pending.current).length > 0) {
            const { creator_name, ...settings } = pending.current

            pending.current = {}
            try {
                if (Object.keys(settings).length > 0)
                    await service.update(gameId, settings)
                // the name can be rejected, which must not affect the other settings
                if (creator_name !== undefined)
                    await service.update(gameId, { creator_name })
            } catch (e) {
                failed = true
                handleError.current(e)
            }
        }
        running.current = false
        setState(failed ? "idle" : "saved")
    }, [gameId])

    const save = useCallback(
        (changes: GameSettings, delay = 0) => {
            pending.current = { ...pending.current, ...changes }
            setState("saving")
            clearTimeout(timer.current)
            timer.current = setTimeout(() => void flush(), delay)
        },
        [flush],
    )

    // don't lose changes when leaving the page
    useEffect(() => () => void flush(), [flush])

    return { save, flush, state }
}
