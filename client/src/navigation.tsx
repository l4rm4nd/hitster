import EventManager from "@lomray/event-manager"
import { useLocalStorage } from "@uidotdev/usehooks"
import {
    type MouseEvent,
    useCallback,
    useEffect,
    useRef,
    useState,
} from "react"
import Container from "react-bootstrap/Container"
import Nav from "react-bootstrap/Nav"
import NavDropdown from "react-bootstrap/NavDropdown"
import Navbar from "react-bootstrap/Navbar"
import Overlay from "react-bootstrap/Overlay"
import Popover from "react-bootstrap/Popover"
import { useTranslation } from "react-i18next"
import { BsDatabaseCheck, BsDatabaseExclamation } from "react-icons/bs"
import { NavLink, useNavigate } from "react-router"
import { User } from "./entities"
import { Events, HitsProgressUpdateData } from "./events"
import SettingsModal from "./modals/settings"
import ShortcutsModal from "./modals/shortcuts"

export default function Navigation({
    user,
    onResize,
}: {
    user: User | null
    onResize: (size: number) => void
}) {
    const navRef = useRef<HTMLElement | null>(null)
    const navigate = useNavigate()
    const { t } = useTranslation()
    const [expanded, setExpanded] = useState(false)
    const [showSettings, setShowSettings] = useState(false)
    const [showShortcuts, setShowShortcuts] = useState(false)
    const [showHitsStatus, setShowHitsStatus] = useState(false)
    const [hitsStatus, setHitsStatus] = useState<HitsProgressUpdateData>({
        available: 0,
        downloading: 0,
        processing: 0,
        paused: false,
    })
    const [, setWelcome] = useLocalStorage("welcome")
    const [popoverTarget, setPopoverTarget] =
        useState<HTMLAnchorElement | null>(null)
    const popoverRef = useRef<HTMLDivElement | null>(null)

    const handleResize = useCallback(() => {
        onResize(navRef.current!.offsetHeight)
    }, [navRef, onResize])

    useEffect(() => {
        handleResize()
        window.addEventListener("resize", handleResize)
        const unsubscribeHitsStatus = EventManager.subscribe(
            Events.hitsProgressUpdate,
            (e: HitsProgressUpdateData) => {
                setHitsStatus(e)
            },
        )
        return () => {
            window.removeEventListener("resize", handleResize)
            unsubscribeHitsStatus()
        }
    }, [handleResize])

    return (
        <>
            <Navbar
                collapseOnSelect
                expanded={expanded}
                onToggle={setExpanded}
                expand="lg"
                aria-label={t("navigation")}
                fixed="top"
                ref={navRef}
                bg="primary"
                data-bs-theme="dark"
            >
                <Container fluid="lg">
                    <Navbar.Brand
                        as={NavLink}
                        to="/"
                        onClick={() => setExpanded(false)}
                    >
                        Hitster
                    </Navbar.Brand>
                    <Nav
                        ref={popoverRef}
                        className="ms-auto me-2 order-lg-last"
                    >
                        <Nav.Item>
                            <Nav.Link
                                aria-expanded={showHitsStatus}
                                onClick={(e: MouseEvent<HTMLAnchorElement>) => {
                                    setShowHitsStatus(!showHitsStatus)
                                    setPopoverTarget(e.currentTarget)
                                }}
                            >
                                {hitsStatus.downloading > 0 ||
                                hitsStatus.processing > 0 ? (
                                    <BsDatabaseExclamation
                                        title={t("hitStatusProcessingTitle")}
                                        size="2em"
                                    />
                                ) : (
                                    <BsDatabaseCheck
                                        title={t("hitStatusFinishedTitle")}
                                        size="2em"
                                    />
                                )}
                            </Nav.Link>
                        </Nav.Item>
                        <Overlay
                            show={showHitsStatus}
                            target={popoverTarget}
                            placement="bottom"
                            container={popoverRef}
                            containerPadding={20}
                            rootClose
                            onHide={() => setShowHitsStatus(false)}
                        >
                            <Popover id="hits-status-popover">
                                <Popover.Header as="h3">
                                    {hitsStatus.downloading > 0 ||
                                    hitsStatus.processing > 0
                                        ? t("hitStatusProcessingTitle")
                                        : t("hitStatusFinishedTitle")}
                                </Popover.Header>
                                <Popover.Body>
                                    {hitsStatus.downloading > 0 ||
                                    hitsStatus.processing > 0
                                        ? t("hitStatusProcessingMessage", {
                                              downloading:
                                                  hitsStatus.downloading.toString() +
                                                  " " +
                                                  t("downloading", {
                                                      count: hitsStatus.downloading,
                                                      hits: t("hit", {
                                                          count: hitsStatus.downloading,
                                                      }),
                                                  }),
                                              processing:
                                                  hitsStatus.processing.toString() +
                                                  " " +
                                                  t("processing", {
                                                      count: hitsStatus.processing,
                                                      hits: t("hit", {
                                                          count: hitsStatus.processing,
                                                      }),
                                                  }),
                                              downloaded:
                                                  hitsStatus.available.toString() +
                                                  " " +
                                                  t("downloaded", {
                                                      count: hitsStatus.available,
                                                      hits: t("hit", {
                                                          count: hitsStatus.available,
                                                      }),
                                                  }),
                                          })
                                        : t("hitStatusFinishedMessage", {
                                              count: hitsStatus.available,
                                              hits:
                                                  hitsStatus.available.toString() +
                                                  " " +
                                                  t("hit", {
                                                      count: hitsStatus.available,
                                                  }),
                                          })}
                                    {hitsStatus.paused ? (
                                        <p className="mt-2 mb-0">
                                            {t("hitStatusPaused")}
                                        </p>
                                    ) : null}
                                </Popover.Body>
                            </Popover>
                        </Overlay>
                    </Nav>
                    <Navbar.Toggle label={t("mainMenu")} />
                    <Navbar.Collapse>
                        <Nav activeKey={location.pathname} className="me-auto">
                            <Nav.Link as={NavLink} eventKey="/" to="/">
                                {t("gameLobby")}
                            </Nav.Link>
                            <Nav.Link as={NavLink} eventKey="/hits" to="/hits">
                                {t("browseHits")}
                            </Nav.Link>
                            <Nav.Link
                                as="button"
                                eventKey="welcome"
                                onClick={() => setWelcome("false")}
                            >
                                {t("howToPlay")}
                            </Nav.Link>
                            <Nav.Link
                                as="button"
                                eventKey="shortcuts"
                                className="d-none d-lg-block"
                                onClick={() => setShowShortcuts(true)}
                            >
                                {t("keyboardShortcut", { count: 2 })}
                            </Nav.Link>
                            <Nav.Link
                                as="button"
                                eventKey="settings"
                                onClick={() => setShowSettings(true)}
                            >
                                {t("settings")}
                            </Nav.Link>
                        </Nav>
                        <Nav>
                            {user?.virtual === false ? (
                                <NavDropdown
                                    title={t("loggedInAs", {
                                        username: user?.name,
                                    })}
                                >
                                    <NavDropdown.Item
                                        as="button"
                                        eventKey="logout"
                                        onClick={async () => {
                                            const res = await fetch(
                                                "/api/users/logout",
                                                {
                                                    method: "POST",
                                                    credentials: "include",
                                                },
                                            )

                                            if (res.status === 200)
                                                navigate("", { replace: true })
                                        }}
                                    >
                                        {t("logout")}
                                    </NavDropdown.Item>
                                    <NavDropdown.ItemText>
                                        {t("deleteAccount")}
                                    </NavDropdown.ItemText>
                                </NavDropdown>
                            ) : (
                                <NavDropdown
                                    title={
                                        <>
                                            <span className="visually-hidden">
                                                {t("knownAs", {
                                                    username: user?.name,
                                                })}
                                            </span>
                                            <span aria-hidden={true}>
                                                {user?.name}
                                            </span>
                                        </>
                                    }
                                    className="me-auto"
                                >
                                    <NavDropdown.Item
                                        as={NavLink}
                                        eventKey="/login"
                                        to="/login"
                                    >
                                        {t("login")}
                                    </NavDropdown.Item>
                                    <NavDropdown.Item
                                        as={NavLink}
                                        eventKey="/register"
                                        to="/register"
                                    >
                                        {t("register")}
                                    </NavDropdown.Item>
                                </NavDropdown>
                            )}
                        </Nav>
                    </Navbar.Collapse>
                </Container>
            </Navbar>
            <SettingsModal
                show={showSettings}
                onHide={() => setShowSettings(false)}
            />
            <ShortcutsModal
                show={showShortcuts}
                onHide={() => setShowShortcuts(false)}
            />
        </>
    )
}
