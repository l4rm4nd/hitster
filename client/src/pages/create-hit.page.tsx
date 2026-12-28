import { Helmet } from "@dr.pogodin/react-helmet"
import EventManager from "@lomray/event-manager"
import { useMemo, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import { useTranslation } from "react-i18next"
import { Navigate, useLoaderData } from "react-router"
import { useImmer } from "use-immer"
import { useContext } from "../context"
import { FullHit, Pack } from "../entities"
import { Events } from "../events"
import FA from "../focus-anchor"
import HitService from "../services/hits.service"
import { getErrorMessage, isHitComplete, RE_YOUTUBE } from "../utils"
import HitFields from "./hit-fields"

export default function CreateHit() {
    const hitService = useMemo(() => new HitService(), [])
    const { t } = useTranslation()
    const availablePacks = useLoaderData() as Pack[]
    const { user, showError } = useContext()
    const [editingHit, setEditingHit] = useImmer<FullHit>({
        title: "",
        artist: "",
        year: 0,
        belongs_to: "",
        playback_offset: 0,
        yt_id: "",
        packs: [],
    } satisfies FullHit)
    const [youtubeUrl, setYoutubeUrl] = useState("")
    const head = useRef<HTMLElement>(null)
    const isUrlValid = RE_YOUTUBE.test(youtubeUrl)

    return !user?.permissions.write_hits ? (
        <Navigate to="/hits" />
    ) : (
        <>
            <Helmet>
                <title>{t("createHit") + " - Hitster"}</title>
            </Helmet>
            <FA ref={head}>
                <h2>{t("createHit")}</h2>
            </FA>
            <Form onSubmit={(e) => e.preventDefault()}>
                <HitFields
                    hit={editingHit}
                    onChange={setEditingHit}
                    youtubeUrl={youtubeUrl}
                    onYoutubeUrlChange={setYoutubeUrl}
                    packs={availablePacks}
                />
                <Button
                    type="submit"
                    disabled={!isUrlValid || !isHitComplete(editingHit)}
                    onClick={async () => {
                        try {
                            await hitService.createHit(editingHit)
                            setEditingHit({
                                title: "",
                                artist: "",
                                year: 0,
                                belongs_to: "",
                                playback_offset: 0,
                                yt_id: "",
                                packs: editingHit.packs,
                            } satisfies FullHit)
                            setYoutubeUrl("")
                            head.current?.focus()
                            EventManager.publish(Events.hitCreated)
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                >
                    {t("save")}
                </Button>
            </Form>
        </>
    )
}
