import type { GameMode, GameSettings } from "../entities"
import { Game, GamesResponse } from "../entities"
import fetchAuth from "../fetch"

export default class GameService {
    async getAll(): Promise<Game[]> {
        const res = await fetch("/api/games/", {
            method: "GET",
        })
        return GamesResponse.parse(await res.json()).games
    }

    async get(game_id: string): Promise<Game | undefined> {
        const res = await fetch(`/api/games/${game_id}`, {
            method: "GET",
        })

        if (res.status == 200) return Game.parse(await res.json())
        if (res.status !== 404)
            throw { message: "internal api error", status: res.status }
    }

    async delete(game_id: string) {
        const res = await fetchAuth(`/api/games/${game_id}`, {
            method: "DELETE",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async create(mode: GameMode, settings?: GameSettings): Promise<Game> {
        const res = await fetchAuth("/api/games", {
            method: "POST",
            credentials: "include",
            headers: {
                "Content-Type": "application/json",
            },
            body: JSON.stringify({
                mode: mode,
                settings: settings,
            }),
        })

        if (res.status === 201) return Game.parse(await res.json())
        throw { message: (await res.json()).message, status: res.status }
    }

    async join(game_id: string, name = "") {
        const res = await fetchAuth(`/api/games/${game_id}/join`, {
            body: JSON.stringify({ name }),
            headers: {
                "Content-Type": "application/json",
            },
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async rename(game_id: string, name: string) {
        const res = await fetchAuth(`/api/games/${game_id}/name`, {
            body: JSON.stringify({ name }),
            headers: {
                "Content-Type": "application/json",
            },
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async leave(game_id: string) {
        const res = await fetchAuth(`/api/games/${game_id}/leave`, {
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async start(game_id: string) {
        const res = await fetchAuth(`/api/games/${game_id}/start`, {
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async stop(game_id: string) {
        const res = await fetchAuth(`/api/games/${game_id}/stop`, {
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async guess(game_id: string, slot_id: number | null, player_id?: string) {
        const res = await fetchAuth(
            `/api/games/${game_id}/guess/${player_id ?? ""}`,
            {
                body: JSON.stringify({
                    id: slot_id,
                }),
                headers: {
                    "Content-Type": "application/json",
                },
                method: "POST",
                credentials: "include",
            },
        )

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async confirm(game_id: string, confirmation: boolean) {
        const res = await fetchAuth(`/api/games/${game_id}/confirm`, {
            body: JSON.stringify({
                confirm: confirmation,
            }),
            headers: {
                "Content-Type": "application/json",
            },
            method: "POST",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async skip(game_id: string, player_id?: string) {
        const res = await fetchAuth(
            `/api/games/${game_id}/skip/${player_id ?? ""}`,
            {
                method: "POST",
                credentials: "include",
            },
        )

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async claim(game_id: string, player_id?: string) {
        const res = await fetchAuth(
            `/api/games/${game_id}/claim/${player_id ?? ""}`,
            {
                method: "POST",
                credentials: "include",
            },
        )

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async update(game_id: string, settings: GameSettings) {
        const res = await fetchAuth(`/api/games/${game_id}/update`, {
            body: JSON.stringify(settings),
            headers: {
                "Content-Type": "application/json",
            },
            method: "PATCH",
            credentials: "include",
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async addPlayer(game_id: string, player_name: string) {
        const res = await fetchAuth(
            `/api/games/${game_id}/join/${encodeURIComponent(player_name)}`,
            {
                method: "PATCH",
                credentials: "include",
            },
        )

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async kickPlayer(game_id: string, player_id: string) {
        const res = await fetchAuth(
            `/api/games/${game_id}/leave/${player_id}`,
            {
                method: "PATCH",
                credentials: "include",
            },
        )

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    private async bingo(game_id: string, action: string, body?: unknown) {
        const res = await fetchAuth(`/api/games/${game_id}/bingo/${action}`, {
            method: "POST",
            credentials: "include",
            ...(body !== undefined
                ? {
                      body: JSON.stringify(body),
                      headers: { "Content-Type": "application/json" },
                  }
                : {}),
        })

        if (res.status == 200) return
        throw { message: (await res.json()).message, status: res.status }
    }

    async bingoSpin(game_id: string) {
        await this.bingo(game_id, "spin")
    }

    async bingoSkip(game_id: string) {
        await this.bingo(game_id, "skip")
    }

    async bingoNext(game_id: string) {
        await this.bingo(game_id, "next")
    }

    async bingoContinue(game_id: string) {
        await this.bingo(game_id, "continue")
    }

    async bingoAnswer(
        game_id: string,
        answer: string | null,
        player_id?: string,
    ) {
        await this.bingo(game_id, `answer/${player_id ?? ""}`, { answer })
    }

    async bingoMark(game_id: string, cell: number, player_id?: string) {
        await this.bingo(game_id, `mark/${player_id ?? ""}`, { cell })
    }

    async bingoErase(
        game_id: string,
        target: { player: string; cell: number } | null,
        player_id?: string,
    ) {
        await this.bingo(game_id, `erase/${player_id ?? ""}`, { target })
    }

    async bingoJudge(
        game_id: string,
        decision: { player: string; correct: boolean },
    ) {
        await this.bingo(game_id, "judge", decision)
    }
}
