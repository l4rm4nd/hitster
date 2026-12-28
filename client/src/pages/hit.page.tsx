import { Helmet } from "@dr.pogodin/react-helmet"
import EventManager from "@lomray/event-manager"
import deepcopy from "deep-copy"
import natsort from "natsort"
import { useEffect, useMemo, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import Table from "react-bootstrap/Table"
import { useTranslation } from "react-i18next"
import { BsFillPencilFill, BsFillTrash3Fill } from "react-icons/bs"
import { Link, useLoaderData, useNavigate } from "react-router"
import YouTube from "react-youtube"
import { useImmer } from "use-immer"
import { useContext } from "../context"
import { FullHit, HitIssueType, Pack } from "../entities"
import { Events, IssueCreatedData, IssueDeletedData } from "../events"
import FA from "../focus-anchor"
import { useRevalidate } from "../hooks"
import ConfirmDeleteModal from "../modals/confirm-delete"
import ReportHitIssueModal from "../modals/report-hit-issue"
import HitService from "../services/hits.service"
import { getErrorMessage, isHitComplete, RE_YOUTUBE } from "../utils"
import HitFields from "./hit-fields"

export default function Hit() {
    const hitService = useMemo(() => new HitService(), [])
    const sorter = useMemo(() => natsort(), [])
    const { t } = useTranslation()
    const [hit, availablePacks] = useLoaderData() as [FullHit, Pack[]]
    const { user, showError } = useContext()
    const [editing, setEditing] = useState(false)
    const [editingHit, setEditingHit] = useImmer<FullHit>({
        title: "",
        artist: "",
        year: 0,
        belongs_to: "",
        playback_offset: 0,
        yt_id: "",
        packs: [],
        id: "",
    } satisfies FullHit)
    const [youtubeUrl, setYoutubeUrl] = useState("")
    const isUrlValid = RE_YOUTUBE.test(youtubeUrl)
    const [showDeleteHitModal, setShowDeleteHitModal] = useState(false)
    const [showReportIssueModal, setShowReportIssueModal] = useState(false)
    const [issueToDelete, setIssueToDelete] = useState<string | undefined>()
    const reload = useRevalidate()
    const navigate = useNavigate()
    const canDeleteIssues = useMemo(
        () => user?.permissions.delete_issues === true,
        [user],
    )
    const canReadIssues = useMemo(
        () => user?.permissions.read_issues === true,
        [user],
    )

    useEffect(() => {
        if (!canReadIssues || !hit.id) return

        const unsubscribeIssueCreated = EventManager.subscribe(
            Events.issueCreated,
            (e: IssueCreatedData) => {
                if (e.issue.hit_id === hit.id) reload()
            },
        )
        const unsubscribeIssueDeleted = EventManager.subscribe(
            Events.issueDeleted,
            (e: IssueDeletedData) => {
                if (e.hitId === hit.id) reload()
            },
        )

        return () => {
            unsubscribeIssueCreated()
            unsubscribeIssueDeleted()
        }
    }, [canReadIssues, hit.id, reload])

    return (
        <>
            <Helmet>
                <title>{`${hit.artist}: ${hit.title} - Hitster`}</title>
            </Helmet>
            <FA>
                <h2>{`${hit.artist}: ${hit.title}`}</h2>
            </FA>
            {editing ? null : (
                <div className="hit-actions">
                    {user?.permissions.write_hits ? (
                        <>
                            <Button
                                onClick={() => {
                                    setEditingHit(deepcopy(hit))
                                    setYoutubeUrl(
                                        `https://www.youtube.com/watch?v=${hit.yt_id}`,
                                    )
                                    setEditing(true)
                                }}
                            >
                                <BsFillPencilFill aria-hidden={true} />{" "}
                                {t("edit")}
                            </Button>
                            <Button
                                variant="outline-danger"
                                onClick={() => setShowDeleteHitModal(true)}
                            >
                                <BsFillTrash3Fill aria-hidden={true} />{" "}
                                {t("delete")}
                            </Button>
                        </>
                    ) : null}
                    {user?.permissions.write_issues ? (
                        <Button
                            variant="outline-secondary"
                            onClick={() => setShowReportIssueModal(true)}
                        >
                            {t("reportIssue")}
                        </Button>
                    ) : null}
                </div>
            )}
            {showDeleteHitModal ? (
                <ConfirmDeleteModal
                    title={t("deleteHit")}
                    subject={`${hit.artist}: ${hit.title}`}
                    question={t("deleteHitQuestion")}
                    onHide={async (yes) => {
                        setShowDeleteHitModal(false)
                        if (!yes) return
                        try {
                            await hitService.deleteHit(hit.id!)
                            navigate(-1)
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                />
            ) : null}
            {user?.permissions.write_issues ? (
                <ReportHitIssueModal
                    show={showReportIssueModal}
                    hitId={hit.id ?? ""}
                    onHide={() => setShowReportIssueModal(false)}
                />
            ) : null}
            {issueToDelete ? (
                <ConfirmDeleteModal
                    title={t("deleteIssue")}
                    question={t("deleteIssueQuestion")}
                    onHide={async (yes) => {
                        setIssueToDelete(undefined)
                        if (!yes) return
                        try {
                            await hitService.deleteIssue(hit.id!, issueToDelete)
                            reload()
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                />
            ) : null}
            {editing ? (
                <Form
                    onSubmit={async (e) => {
                        e.preventDefault()
                        try {
                            await hitService.updateHit(editingHit)
                            setEditing(false)
                            reload()
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                >
                    <HitFields
                        hit={editingHit}
                        onChange={setEditingHit}
                        youtubeUrl={youtubeUrl}
                        onYoutubeUrlChange={setYoutubeUrl}
                        packs={availablePacks}
                    />
                    <div className="hit-actions">
                        <Button
                            type="submit"
                            disabled={!isUrlValid || !isHitComplete(editingHit)}
                        >
                            {t("save")}
                        </Button>
                        <Button
                            variant="outline-secondary"
                            onClick={() => setEditing(false)}
                        >
                            {t("cancel")}
                        </Button>
                    </div>
                </Form>
            ) : (
                <>
                    <dl className="hit-details">
                        <dt>{t("title")}</dt>
                        <dd>{hit.title}</dd>
                        <dt>{t("artist")}</dt>
                        <dd>{hit.artist}</dd>
                        <dt>{t("year")}</dt>
                        <dd>{hit.year}</dd>
                        <dt>{t("belongsTo")}</dt>
                        <dd>{hit.belongs_to || "---"}</dd>
                        <dt>{t("pack", { count: hit.packs.length })}</dt>
                        <dd>
                            {hit.packs.length === 0 ? "---" : null}
                            <ul className="list-unstyled mb-0">
                                {availablePacks
                                    .filter((p) => hit.packs.includes(p.id))
                                    .toSorted((a, b) => sorter(a.name, b.name))
                                    .map((p) => (
                                        <li key={p.id}>
                                            <Link to={`/hits/?packs=${p.id}`}>
                                                {p.name}
                                            </Link>
                                        </li>
                                    ))}
                            </ul>
                        </dd>
                    </dl>
                    <YouTube
                        className="hit-video"
                        videoId={hit.yt_id}
                        opts={{
                            playerVars: {
                                start: hit.playback_offset,
                                autoplay: 0,
                            },
                        }}
                    />
                </>
            )}
            {canReadIssues && !editing ? (
                <>
                    <h3>
                        {t("issuesHeading", {
                            count: hit.issues ? hit.issues.length : 0,
                        })}
                    </h3>
                    <Table responsive>
                        <thead>
                            <tr>
                                <th>{t("type")}</th>
                                <th>{t("message")}</th>
                                <th>{t("createdAt")}</th>
                                <th>{t("lastModified")}</th>
                                {canDeleteIssues ? (
                                    <th>{t("action")}</th>
                                ) : null}
                            </tr>
                        </thead>
                        <tbody>
                            {hit.issues && hit.issues.length > 0 ? (
                                hit.issues.map((issue) => (
                                    <tr key={issue.id}>
                                        <td>
                                            {issue.type === HitIssueType.Auto
                                                ? t("automatic")
                                                : t("custom")}
                                        </td>
                                        <td>{issue.message}</td>
                                        <td>
                                            {issue.created_at.toLocaleString()}
                                        </td>
                                        <td>
                                            {issue.last_modified.toLocaleString()}
                                        </td>
                                        {canDeleteIssues ? (
                                            <td>
                                                <Button
                                                    size="sm"
                                                    variant="outline-danger"
                                                    onClick={() =>
                                                        setIssueToDelete(
                                                            issue.id,
                                                        )
                                                    }
                                                >
                                                    {t("delete")}
                                                </Button>
                                            </td>
                                        ) : null}
                                    </tr>
                                ))
                            ) : (
                                <tr>
                                    <td colSpan={canDeleteIssues ? 5 : 4}>
                                        {t("noIssues")}
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </Table>
                </>
            ) : (
                ""
            )}
        </>
    )
}
