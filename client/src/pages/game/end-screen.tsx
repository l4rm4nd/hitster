import Modal from "react-bootstrap/Modal"
import Table from "react-bootstrap/Table"
import { useTranslation } from "react-i18next"
import { useContext } from "../../context"
import type { Game, Player } from "../../entities"
import BingoCard from "./bingo/bingo-card"

export default function GameEndScreen({
    game,
    show,
    onHide,
    winner,
}: {
    game: Game
    show: boolean
    onHide: () => void
    winner: Player | null
}) {
    const { t } = useTranslation()
    const { user } = useContext()

    return (
        <Modal show={show} onHide={onHide}>
            <Modal.Header closeButton closeLabel={t("close")}>
                <Modal.Title>{t("gameEnded")}</Modal.Title>
            </Modal.Header>
            <Modal.Body>
                <h2 className="h4">
                    {winner?.id === user?.id
                        ? t("youWin")
                        : winner !== null
                          ? t("otherWins", { player: winner.name })
                          : t("nooneWins")}
                </h2>
                <p>{t("finalScore")}</p>
                {game.bingo ? (
                    <div className="bingo-opponents-grid">
                        {game.bingo.players
                            .toSorted(
                                (a, b) =>
                                    Number(b.id === winner?.id) -
                                    Number(a.id === winner?.id),
                            )
                            .map((p) => {
                                const name =
                                    game.players.find((q) => q.id === p.id)
                                        ?.name ?? ""
                                return (
                                    <div key={p.id}>
                                        <p className="mb-1 text-truncate">
                                            {name}
                                        </p>
                                        <BingoCard
                                            player={p}
                                            name={name}
                                            mini
                                        />
                                    </div>
                                )
                            })}
                    </div>
                ) : (
                    <Table responsive>
                        <thead>
                            <tr>
                                <th>{t("player", { count: 1 })}</th>
                                <th>{t("token", { count: 2 })}</th>
                                <th>{t("hit", { count: 2 })}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {game.players.map((p) => (
                                <tr key={`player-${p.id}`}>
                                    <td>{p.name}</td>
                                    <td>{p.tokens}</td>
                                    <td>{p.hits.length}</td>
                                </tr>
                            ))}
                        </tbody>
                    </Table>
                )}
            </Modal.Body>
        </Modal>
    )
}
