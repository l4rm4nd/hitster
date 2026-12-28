import type { FullHit, Pack } from "./entities"

export const RE_YOUTUBE =
    /(?:youtube\.com\/(?:[^/]+\/.+\/|(?:v|e(?:mbed)?)\/|.*[?&]v=)|youtu\.be\/)([^"&?/\s]{11})/i

/** whether all the required fields are filled in, except for the video */
export function isHitComplete(hit: FullHit): boolean {
    return hit.title.trim() !== "" && hit.artist.trim() !== "" && hit.year > 0
}

export function filterPacks(packs: Pack[], text: string): Pack[] {
    return packs.filter((pack) =>
        pack.name.toLowerCase().includes(text.trim().toLowerCase()),
    )
}

export const MAX_NAME_LENGTH = 30

const NAME_KEY = "hitster-name"

/** the name to use for new games on this device, empty if the user didn't choose one yet */
export function getSavedName(): string {
    return localStorage.getItem(NAME_KEY) ?? ""
}

export function saveName(name: string) {
    if (name.trim() === "") localStorage.removeItem(NAME_KEY)
    else localStorage.setItem(NAME_KEY, name.trim())
}

export function getErrorMessage(error: unknown): string {
    if (error instanceof Error) return error.message
    if (typeof error === "string") return error
    if (
        typeof error === "object" &&
        error !== null &&
        "message" in error &&
        typeof error.message === "string"
    ) {
        return error.message
    }

    return "Unknown error"
}

/** the message of an API response, or the response itself if it isn't JSON, e.g. when a proxy answers */
export function getResponseMessage(body: string): string {
    try {
        return JSON.parse(body).message ?? body
    } catch {
        return body
    }
}
