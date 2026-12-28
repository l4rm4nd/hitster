import natsort from "natsort"
import { useEffect, useMemo, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import Modal from "react-bootstrap/Modal"
import { useTranslation } from "react-i18next"
import { BsFillPencilFill, BsFillTrash3Fill, BsPlusLg } from "react-icons/bs"
import { Link } from "react-router"
import { useImmer } from "use-immer"
import { useContext } from "../../context"
import { Pack } from "../../entities"
import ConfirmDeleteModal from "../../modals/confirm-delete"
import { PackList, SelectAllPacks } from "../../pack-list"
import HitService from "../../services/hits.service"
import { filterPacks, getErrorMessage } from "../../utils"

/** asks for the name of a new or an existing pack */
function PackNameModal({
    title,
    initialName = "",
    submitLabel,
    onSubmit,
    onHide,
}: {
    title: string
    initialName?: string
    submitLabel: string
    onSubmit: (name: string) => Promise<void>
    onHide: () => void
}) {
    const { t } = useTranslation()
    const { showError } = useContext()
    const [name, setName] = useState(initialName)
    const [saving, setSaving] = useState(false)

    return (
        <Modal show onHide={onHide}>
            <Form
                onSubmit={async (e) => {
                    e.preventDefault()
                    setSaving(true)
                    try {
                        await onSubmit(name.trim())
                    } catch (e) {
                        showError(getErrorMessage(e))
                    } finally {
                        setSaving(false)
                    }
                }}
            >
                <Modal.Header closeButton closeLabel={t("cancel")}>
                    <Modal.Title>{title}</Modal.Title>
                </Modal.Header>
                <Modal.Body>
                    <Form.Group controlId="pack-name">
                        <Form.Label>{t("name")}</Form.Label>
                        <Form.Control
                            type="text"
                            autoFocus
                            autoComplete="off"
                            value={name}
                            onChange={(e) => setName(e.currentTarget.value)}
                        />
                    </Form.Group>
                </Modal.Body>
                <Modal.Footer>
                    <Button variant="outline-secondary" onClick={onHide}>
                        {t("cancel")}
                    </Button>
                    <Button
                        type="submit"
                        disabled={saving || name.trim() === ""}
                    >
                        {submitLabel}
                    </Button>
                </Modal.Footer>
            </Form>
        </Modal>
    )
}

export default function PacksModal({
    packs: initialPacks,
    onHide,
    show,
    selected,
}: {
    packs: Pack[]
    /** all is true if no pack was deselected, including packs that were just created */
    onHide: (selected: string[], all: boolean) => void
    show: boolean
    /** allows to select packs if set, otherwise the packs are only listed */
    selected?: string[]
}) {
    const sorter = useMemo(() => natsort(), [])
    const hitService = useMemo(() => new HitService(), [])
    const [packs, setPacks] = useImmer<Pack[]>([])
    const [selectedPacks, setSelectedPacks] = useImmer<string[]>([])
    const [filter, setFilter] = useState("")
    const [creating, setCreating] = useState(false)
    const [packToEdit, setPackToEdit] = useState<Pack>()
    const [packToDelete, setPackToDelete] = useState<Pack>()
    const { t } = useTranslation()
    const { user, showError } = useContext()
    const canWrite = user?.permissions.write_packs === true

    const visiblePacks = filterPacks(packs, filter)

    useEffect(() => {
        setSelectedPacks(selected ?? [])
        setPacks(initialPacks)
    }, [selected, setSelectedPacks, initialPacks, setPacks])

    const hide = () => {
        setFilter("")
        onHide(selectedPacks, selectedPacks.length === packs.length)
    }

    return (
        <>
            <Modal
                show={show}
                onHide={hide}
                scrollable
                // on phones, both dialogs would look like a single one
                contentClassName={
                    creating || packToEdit || packToDelete
                        ? "invisible"
                        : undefined
                }
            >
                <Modal.Header closeButton closeLabel={t("close")}>
                    <Modal.Title>{t("pack", { count: 2 })}</Modal.Title>
                </Modal.Header>
                {selected ? (
                    <>
                        <div className="pack-toolbar">
                            <Form.Control
                                type="search"
                                aria-label={t("searchPacks")}
                                placeholder={t("searchPacks")}
                                autoComplete="off"
                                value={filter}
                                onChange={(e) =>
                                    setFilter(e.currentTarget.value)
                                }
                            />
                            {canWrite ? (
                                <Button
                                    variant="outline-primary"
                                    onClick={() => setCreating(true)}
                                >
                                    <BsPlusLg aria-hidden={true} />{" "}
                                    {t("createPack")}
                                </Button>
                            ) : null}
                            <SelectAllPacks
                                packs={visiblePacks}
                                selected={selectedPacks}
                                onChange={setSelectedPacks}
                            />
                        </div>
                        <Modal.Body className="py-0">
                            <PackList
                                packs={visiblePacks}
                                selected={selectedPacks}
                                onChange={setSelectedPacks}
                                renderActions={
                                    canWrite
                                        ? (pack) => (
                                              <div className="pack-actions">
                                                  <Button
                                                      variant="outline-secondary"
                                                      aria-label={`${t("editPack")}: ${pack.name}`}
                                                      title={t("editPack")}
                                                      onClick={() =>
                                                          setPackToEdit(pack)
                                                      }
                                                  >
                                                      <BsFillPencilFill
                                                          aria-hidden={true}
                                                      />
                                                  </Button>
                                                  <Button
                                                      variant="outline-danger"
                                                      aria-label={`${t("deletePack")}: ${pack.name}`}
                                                      title={t("deletePack")}
                                                      onClick={() =>
                                                          setPackToDelete(pack)
                                                      }
                                                  >
                                                      <BsFillTrash3Fill
                                                          aria-hidden={true}
                                                      />
                                                  </Button>
                                              </div>
                                          )
                                        : undefined
                                }
                            />
                        </Modal.Body>
                        <Modal.Footer className="justify-content-between">
                            <span>{`${selectedPacks.length} / ${packs.length}`}</span>
                            <Button onClick={hide}>{t("showHits")}</Button>
                        </Modal.Footer>
                    </>
                ) : (
                    <Modal.Body className="py-0">
                        <ul className="pack-list">
                            {visiblePacks
                                .toSorted((a, b) => sorter(a.name, b.name))
                                .map((pack) => (
                                    <li key={pack.id}>
                                        <Link to={`/hits/?packs=${pack.id}`}>
                                            {pack.name}
                                        </Link>
                                    </li>
                                ))}
                        </ul>
                    </Modal.Body>
                )}
            </Modal>
            {creating ? (
                <PackNameModal
                    title={t("createPack")}
                    submitLabel={t("createPack")}
                    onHide={() => setCreating(false)}
                    onSubmit={async (name) => {
                        const pack = await hitService.createPack(name)

                        // keep showing the hits of all packs
                        if (selectedPacks.length === packs.length)
                            setSelectedPacks([...selectedPacks, pack.id])
                        setPacks([...packs, pack])
                        setFilter("")
                        setCreating(false)
                    }}
                />
            ) : null}
            {packToEdit ? (
                <PackNameModal
                    title={t("editPack")}
                    initialName={packToEdit.name}
                    submitLabel={t("save")}
                    onHide={() => setPackToEdit(undefined)}
                    onSubmit={async (name) => {
                        await hitService.updatePack(packToEdit.id, name)
                        setPacks((packs) =>
                            packs.map((p) =>
                                p.id === packToEdit.id ? { ...p, name } : p,
                            ),
                        )
                        setPackToEdit(undefined)
                    }}
                />
            ) : null}
            {packToDelete ? (
                <ConfirmDeleteModal
                    title={t("deletePack")}
                    subject={packToDelete.name}
                    question={t("deletePackQuestion")}
                    onHide={async (yes) => {
                        const { id } = packToDelete

                        setPackToDelete(undefined)
                        if (!yes) return
                        try {
                            await hitService.deletePack(id)
                            setSelectedPacks((ids) =>
                                ids.filter((i) => i !== id),
                            )
                            setPacks((packs) =>
                                packs.filter((p) => p.id !== id),
                            )
                        } catch (e) {
                            showError(getErrorMessage(e))
                        }
                    }}
                />
            ) : null}
        </>
    )
}
