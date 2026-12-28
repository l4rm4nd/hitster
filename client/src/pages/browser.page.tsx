import { Helmet } from "@dr.pogodin/react-helmet"
import EventManager from "@lomray/event-manager"
import { toCamelCase, toPascalCase } from "js-convert-case"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import Button from "react-bootstrap/Button"
import Form from "react-bootstrap/Form"
import Pagination from "react-bootstrap/Pagination"
import Spinner from "react-bootstrap/Spinner"
import Table from "react-bootstrap/Table"
import { useTranslation } from "react-i18next"
import { BsArrowDown, BsArrowUp, BsFunnelFill } from "react-icons/bs"
import { Link, useLoaderData, useSearchParams } from "react-router"
import { useContext } from "../context"
import {
    HitQueryPart,
    HitSearchFilter,
    HitSearchQuery,
    Pack,
    PaginatedHitsResponse,
    SortBy,
    SortDirection,
} from "../entities"
import {
    Events,
    IssueCreatedData,
    IssueDeletedData,
    NotificationData,
} from "../events"
import FA from "../focus-anchor"
import { useMediaQuery } from "../hooks"
import HitService from "../services/hits.service"
import PacksModal from "./browser/packs"

const PAGE_RANGE = 4
const PAGE_SIZE = 50
const PAGE_SKIPS = [10, 50, 100, 500, 1000]
const SEARCH_DELAY = 500
const COLUMNS: SortBy[] = [
    SortBy.Title,
    SortBy.Artist,
    SortBy.Year,
    SortBy.BelongsTo,
]
const DEFAULT_SORT_BY: SortBy[] = [
    SortBy.Title,
    SortBy.Artist,
    SortBy.BelongsTo,
    SortBy.Year,
]
/** filters that are typed in, named like their URL parameters */
const TEXT_FILTERS = [
    "q",
    "title",
    "artist",
    "belongs_to",
    "year_from",
    "year_to",
] as const

type TextFilter = (typeof TEXT_FILTERS)[number]
type TextFilters = Record<TextFilter, string>

const EMPTY_TEXT_FILTERS: TextFilters = {
    q: "",
    title: "",
    artist: "",
    belongs_to: "",
    year_from: "",
    year_to: "",
}

function sameTextFilters(a: TextFilters, b: TextFilters) {
    return TEXT_FILTERS.every((filter) => a[filter] === b[filter])
}

/** a year that is still being typed must not hide all the hits */
function isComplete(filter: TextFilter, value: string) {
    return !filter.startsWith("year_") || value === "" || value.length === 4
}

export default function Browser() {
    const availablePacks = useLoaderData() as Pack[]
    const hitService = useMemo(() => new HitService(), [])
    const { t } = useTranslation()
    const [searching, setSearching] = useState(true)
    const [hitResults, setHitResults] = useState<PaginatedHitsResponse>({
        results: [],
        start: 0,
        end: 0,
        total: 0,
    } satisfies PaginatedHitsResponse)
    const isWide = useMediaQuery("(min-width: 768px)")
    const [showFilters, setShowFilters] = useState(false)
    const [showPackFilter, setShowPackFilter] = useState(false)
    const [hitWithPacks, setHitWithPacks] = useState<string>()
    const resultsRef = useRef<HTMLDivElement | null>(null)
    const latestSearch = useRef(0)
    const { user } = useContext()
    const canReadIssues = useMemo(
        () => user?.permissions.read_issues === true,
        [user],
    )
    const issueParts = useMemo(
        () => (canReadIssues ? [HitQueryPart.Issues] : undefined),
        [canReadIssues],
    )
    const [searchParams, setSearchParams] = useSearchParams()
    const availablePackIds = useMemo(
        () => availablePacks.map((pack) => pack.id),
        [availablePacks],
    )
    const getPacksQuery = useCallback(
        (selectedPacks: readonly string[]) => {
            if (selectedPacks.length === availablePackIds.length) return
            if (selectedPacks.length === 0) return []
            return Array.from(selectedPacks)
        },
        [availablePackIds.length],
    )
    const updateSearchParams = useCallback(
        (
            update: (params: URLSearchParams) => void,
            options?: { replace?: boolean },
        ) => {
            setSearchParams((current) => {
                const next = new URLSearchParams(current)
                update(next)
                return next
            }, options)
        },
        [setSearchParams],
    )
    const {
        filters,
        packs,
        packsQuery,
        page,
        textFilters,
        sortBy,
        sortDirection,
    } = useMemo(() => {
        const currentPage = Math.max(
            parseInt(searchParams.get("p") ?? "1", 10) || 1,
            1,
        )
        const currentTextFilters = { ...EMPTY_TEXT_FILTERS }

        TEXT_FILTERS.forEach((filter) => {
            currentTextFilters[filter] = searchParams.get(filter) ?? ""
        })

        const packParams = searchParams.getAll("packs")
        const unpackedOnly =
            packParams.length > 0 && packParams.every((pack) => pack === "")
        const selectedPacks = unpackedOnly
            ? []
            : packParams.length === 0
              ? availablePackIds
              : availablePacks
                    .filter((pack) => packParams.includes(pack.id))
                    .map((pack) => pack.id)
        const parsedFilters = searchParams
            .getAll("filter")
            .reduce((acc, filterKey) => {
                const filter =
                    HitSearchFilter[
                        toPascalCase(filterKey) as keyof typeof HitSearchFilter
                    ]

                if (filter) acc.push(filter)
                return acc
            }, [] as HitSearchFilter[])
        const activeFilters = parsedFilters.filter(
            (filter) => filter !== HitSearchFilter.HasIssues || canReadIssues,
        )
        const currentSortDirection =
            SortDirection[
                toPascalCase(
                    searchParams.get("sort_direction") ?? "ascending",
                ) as keyof typeof SortDirection
            ] ?? SortDirection.Ascending

        let sortCriteria = searchParams.getAll("sort_by")

        if (sortCriteria.length === 0) sortCriteria = DEFAULT_SORT_BY
        else
            sortCriteria = sortCriteria.reduce((acc, sortKey) => {
                const criteria =
                    SortBy[toPascalCase(sortKey) as keyof typeof SortBy]

                if (criteria) acc.push(criteria)
                return acc
            }, [] as SortBy[])

        return {
            filters: activeFilters,
            packs: selectedPacks,
            packsQuery: unpackedOnly ? [] : getPacksQuery(selectedPacks),
            page: currentPage,
            textFilters: currentTextFilters,
            sortBy: sortCriteria as SortBy[],
            sortDirection: currentSortDirection,
        }
    }, [
        searchParams,
        availablePackIds,
        availablePacks,
        canReadIssues,
        getPacksQuery,
    ])

    const [drafts, setDrafts] = useState(textFilters)
    const writtenFilters = useRef(textFilters)
    const packsOfHit = useMemo(() => {
        const hit = hitResults.results.find((hit) => hit.id === hitWithPacks)
        return availablePacks.filter((pack) => hit?.packs.includes(pack.id))
    }, [availablePacks, hitResults.results, hitWithPacks])
    const pageCount = Math.max(Math.ceil(hitResults.total / PAGE_SIZE), 1)
    const columnFilterCount =
        TEXT_FILTERS.filter(
            (filter) => filter !== "q" && textFilters[filter] !== "",
        ).length +
        filters.length +
        (packsQuery === undefined ? 0 : 1)

    const search = useCallback(
        async (query: HitSearchQuery) => {
            const id = ++latestSearch.current

            setSearching(true)
            try {
                const results = await hitService.searchHits({
                    ...query,
                    parts: issueParts,
                })

                // a newer search is already running
                if (id !== latestSearch.current) return

                EventManager.publish(Events.notification, {
                    toast: false,
                    interruptTts: true,
                    text:
                        results.total === 0
                            ? t("noHitsFound")
                            : t("showResults", {
                                  start: results.start,
                                  end: results.end,
                                  total: results.total,
                              }),
                } satisfies NotificationData)
                setHitResults(results)
                setHitWithPacks(undefined)
            } finally {
                if (id === latestSearch.current) setSearching(false)
            }
        },
        [hitService, t, issueParts],
    )

    const goToPage = useCallback(
        (page: number) => {
            updateSearchParams((params) => params.set("p", `${page}`))
            // smooth scrolling would be interrupted by the new results
            resultsRef.current?.scrollIntoView({ behavior: "instant" })
        },
        [updateSearchParams],
    )

    const setSorting = useCallback(
        (criteria: SortBy, direction: SortDirection) => {
            updateSearchParams((params) => {
                params.delete("sort_by")
                // keep the previous order for hits that are equal
                ;[criteria, ...sortBy.filter((c) => c !== criteria)].forEach(
                    (c) => params.append("sort_by", c),
                )
                params.set("sort_direction", direction)
                params.set("p", "1")
            })
        },
        [sortBy, updateSearchParams],
    )

    const oppositeDirection =
        sortDirection === SortDirection.Ascending
            ? SortDirection.Descending
            : SortDirection.Ascending

    useEffect(() => {
        void search({
            start: (page - 1) * PAGE_SIZE + 1,
            amount: PAGE_SIZE,
            sort_by: sortBy,
            sort_direction: sortDirection,
            query: textFilters.q,
            packs: packsQuery,
            filters,
            title: textFilters.title,
            artist: textFilters.artist,
            belongs_to: textFilters.belongs_to,
            year_from: textFilters.year_from,
            year_to: textFilters.year_to,
        } satisfies HitSearchQuery)
    }, [filters, page, packsQuery, search, sortBy, sortDirection, textFilters])

    // follow the URL, e.g. when going back, but don't overwrite what is being typed
    useEffect(() => {
        if (sameTextFilters(textFilters, writtenFilters.current)) return

        writtenFilters.current = textFilters
        setDrafts(textFilters)
    }, [textFilters])

    useEffect(() => {
        const next = { ...drafts }

        TEXT_FILTERS.forEach((filter) => {
            if (!isComplete(filter, next[filter]))
                next[filter] = textFilters[filter]
        })

        if (sameTextFilters(next, textFilters)) return

        const timer = setTimeout(() => {
            writtenFilters.current = next
            updateSearchParams(
                (params) => {
                    TEXT_FILTERS.forEach((filter) => {
                        if (next[filter] === "") params.delete(filter)
                        else params.set(filter, next[filter])
                    })
                    params.set("p", "1")
                },
                { replace: true },
            )
        }, SEARCH_DELAY)

        return () => {
            clearTimeout(timer)
        }
    }, [drafts, textFilters, updateSearchParams])

    useEffect(() => {
        if (!canReadIssues) return

        const unsubscribeIssueCreated = EventManager.subscribe(
            Events.issueCreated,
            (e: IssueCreatedData) => {
                setHitResults((current) => {
                    const resultIndex = current.results.findIndex(
                        (hit) => hit.id === e.issue.hit_id,
                    )

                    if (resultIndex === -1) return current

                    const hit = current.results[resultIndex]
                    const existingIssues = hit.issues ?? []

                    if (
                        existingIssues.some((issue) => issue.id === e.issue.id)
                    ) {
                        return current
                    }

                    const results = [...current.results]
                    results[resultIndex] = {
                        ...hit,
                        issues: [...existingIssues, e.issue],
                    }

                    return {
                        ...current,
                        results,
                    }
                })
            },
        )

        const unsubscribeIssueDeleted = EventManager.subscribe(
            Events.issueDeleted,
            (e: IssueDeletedData) => {
                setHitResults((current) => {
                    const resultIndex = current.results.findIndex(
                        (hit) => hit.id === e.hitId,
                    )

                    if (resultIndex === -1) return current

                    const hit = current.results[resultIndex]
                    const existingIssues = hit.issues ?? []
                    const issues = existingIssues.filter(
                        (issue) => issue.id !== e.issueId,
                    )

                    if (issues.length === existingIssues.length) {
                        return current
                    }

                    const results = [...current.results]
                    results[resultIndex] = {
                        ...hit,
                        issues,
                    }

                    return {
                        ...current,
                        results,
                    }
                })
            },
        )

        return () => {
            unsubscribeIssueCreated()
            unsubscribeIssueDeleted()
        }
    }, [canReadIssues])

    const renderTextFilter = (filter: TextFilter, label: string) => (
        <Form.Control
            type={filter.startsWith("year_") ? "text" : "search"}
            inputMode={filter.startsWith("year_") ? "numeric" : undefined}
            maxLength={filter.startsWith("year_") ? 4 : undefined}
            size={isWide ? "sm" : undefined}
            aria-label={t("filterBy", { column: label })}
            placeholder={label}
            autoComplete="off"
            value={drafts[filter]}
            onChange={(e) => {
                const value = e.currentTarget.value

                setDrafts((drafts) => ({
                    ...drafts,
                    [filter]: filter.startsWith("year_")
                        ? value.replace(/\D/g, "")
                        : value,
                }))
            }}
        />
    )

    const renderColumnFilter = (column: SortBy) =>
        column === SortBy.Year ? (
            <div className="year-filter">
                {renderTextFilter("year_from", t("yearFrom"))}
                <span aria-hidden={true}>–</span>
                {renderTextFilter("year_to", t("yearTo"))}
            </div>
        ) : (
            renderTextFilter(column, t(toCamelCase(column)))
        )

    const packFilter = (
        <Button
            variant={packsQuery === undefined ? "outline-secondary" : "primary"}
            size={isWide ? "sm" : undefined}
            aria-haspopup="dialog"
            onClick={() => setShowPackFilter(true)}
        >
            {`${t("pack", { count: 2 })}: ${packs.length} / ${availablePacks.length}`}
        </Button>
    )

    const issueFilter = canReadIssues ? (
        <Form.Check
            type="checkbox"
            id="filter-has-issues"
            label={t("hasIssues")}
            checked={filters.includes(HitSearchFilter.HasIssues)}
            onChange={(e) => {
                const checked = e.currentTarget.checked

                updateSearchParams((params) => {
                    params.delete("filter")
                    if (checked)
                        params.append("filter", HitSearchFilter.HasIssues)
                    params.set("p", "1")
                })
            }}
        />
    ) : null

    const resetFilters =
        columnFilterCount > 0 || !sameTextFilters(drafts, textFilters) ? (
            <Button
                variant="outline-secondary"
                onClick={() => {
                    const reset = { ...EMPTY_TEXT_FILTERS, q: drafts.q }

                    writtenFilters.current = reset
                    setDrafts(reset)
                    updateSearchParams((params) => {
                        TEXT_FILTERS.filter((filter) => filter !== "q").forEach(
                            (filter) => params.delete(filter),
                        )
                        params.delete("packs")
                        params.delete("filter")
                        params.set("p", "1")
                    })
                }}
            >
                {t("resetFilters")}
            </Button>
        ) : null

    const renderPacksButton = (hit: { id: string; packs: string[] }) => (
        <Button
            size="sm"
            variant="outline-secondary"
            aria-haspopup="dialog"
            onClick={() => setHitWithPacks(hit.id)}
        >
            {`${t("pack", { count: hit.packs.length })}: ${hit.packs.length}`}
        </Button>
    )

    const directionIcon =
        sortDirection === SortDirection.Ascending ? (
            <BsArrowUp aria-hidden={true} />
        ) : (
            <BsArrowDown aria-hidden={true} />
        )

    return (
        <>
            <Helmet>
                <title>{t("browseHits")} - Hitster</title>
            </Helmet>
            <FA>
                <h2>{t("browseHits")}</h2>
            </FA>
            <search>
                <Form onSubmit={(e) => e.preventDefault()}>
                    <Form.Control
                        type="search"
                        className="mb-2"
                        size="lg"
                        enterKeyHint="search"
                        aria-label={t("search")}
                        placeholder={t("searchHits")}
                        value={drafts.q}
                        onChange={(e) => {
                            const q = e.currentTarget.value
                            setDrafts((drafts) => ({ ...drafts, q }))
                        }}
                    />
                    {isWide ? null : (
                        <>
                            <div className="hit-toolbar">
                                <Button
                                    variant={
                                        columnFilterCount > 0
                                            ? "primary"
                                            : "outline-secondary"
                                    }
                                    aria-expanded={showFilters}
                                    aria-controls="hit-filters"
                                    onClick={() => setShowFilters((v) => !v)}
                                >
                                    <BsFunnelFill aria-hidden={true} />{" "}
                                    {t("filters")}
                                    {columnFilterCount > 0
                                        ? ` (${columnFilterCount})`
                                        : ""}
                                </Button>
                                <Form.Select
                                    aria-label={t("sortBy")}
                                    value={sortBy[0]}
                                    onChange={(e) =>
                                        setSorting(
                                            e.currentTarget.value as SortBy,
                                            sortDirection,
                                        )
                                    }
                                >
                                    {COLUMNS.map((column) => (
                                        <option key={column} value={column}>
                                            {t(toCamelCase(column))}
                                        </option>
                                    ))}
                                </Form.Select>
                                <Button
                                    variant="outline-secondary"
                                    aria-label={t(sortDirection)}
                                    title={t(sortDirection)}
                                    onClick={() =>
                                        setSorting(sortBy[0], oppositeDirection)
                                    }
                                >
                                    {directionIcon}
                                </Button>
                            </div>
                            <div
                                id="hit-filters"
                                className="panel hit-filters"
                                hidden={!showFilters}
                            >
                                {COLUMNS.map((column) => (
                                    <div key={column}>
                                        {renderColumnFilter(column)}
                                    </div>
                                ))}
                                {packFilter}
                                {issueFilter}
                                {resetFilters}
                            </div>
                        </>
                    )}
                </Form>
            </search>
            <div className="hit-status" ref={resultsRef}>
                <span>
                    {hitResults.total > 0
                        ? t("showResults", {
                              start: hitResults.start,
                              end: hitResults.end,
                              total: hitResults.total,
                          })
                        : searching
                          ? ""
                          : t("noHitsFound")}
                </span>
                {searching ? (
                    <Spinner animation="border" role="status" size="sm">
                        <span className="visually-hidden">{t("loading")}</span>
                    </Spinner>
                ) : null}
                {isWide ? resetFilters : null}
                {user?.permissions.write_hits ? (
                    <div className="hit-status-actions">
                        <Link
                            to="/hits/create"
                            className="btn btn-outline-primary"
                        >
                            {t("createHit")}
                        </Link>
                        <Button
                            variant="outline-secondary"
                            onClick={async () => {
                                const yml = await hitService.exportHits(
                                    textFilters.q,
                                    packsQuery,
                                    textFilters,
                                )
                                const elem = document.createElement("a")
                                elem.setAttribute(
                                    "href",
                                    `data:application/x-yaml;charset=utf-8,${encodeURIComponent(yml)}`,
                                )
                                elem.setAttribute("download", "hits.yml")
                                elem.click()
                                EventManager.publish(Events.downloadStarted)
                            }}
                        >
                            {t("exportHits")}
                        </Button>
                    </div>
                ) : null}
            </div>
            {isWide ? (
                <Table responsive hover className="hit-table">
                    <thead>
                        <tr>
                            {COLUMNS.map((column) => (
                                <th
                                    key={column}
                                    scope="col"
                                    className={`hit-column-${column}`}
                                    aria-sort={
                                        sortBy[0] === column
                                            ? sortDirection
                                            : undefined
                                    }
                                >
                                    <button
                                        type="button"
                                        className="sort-button"
                                        onClick={() =>
                                            setSorting(
                                                column,
                                                sortBy[0] === column
                                                    ? oppositeDirection
                                                    : SortDirection.Ascending,
                                            )
                                        }
                                    >
                                        {t(toCamelCase(column))}{" "}
                                        {sortBy[0] === column
                                            ? directionIcon
                                            : null}
                                    </button>
                                </th>
                            ))}
                            {canReadIssues ? (
                                <th scope="col">{t("issues")}</th>
                            ) : null}
                            <th scope="col">{t("pack", { count: 2 })}</th>
                        </tr>
                        <tr>
                            {COLUMNS.map((column) => (
                                <td key={column}>
                                    {renderColumnFilter(column)}
                                </td>
                            ))}
                            {canReadIssues ? <td>{issueFilter}</td> : null}
                            <td>{packFilter}</td>
                        </tr>
                    </thead>
                    <tbody>
                        {hitResults.results.map((hit) => (
                            <tr key={hit.id}>
                                <td>
                                    <Link to={"/hits/" + hit.id}>
                                        {hit.title}
                                    </Link>
                                </td>
                                <td>{hit.artist}</td>
                                <td>{hit.year}</td>
                                <td>{hit.belongs_to}</td>
                                {canReadIssues ? (
                                    <td>{hit.issues?.length ?? 0}</td>
                                ) : null}
                                <td>{renderPacksButton(hit)}</td>
                            </tr>
                        ))}
                    </tbody>
                </Table>
            ) : (
                <ul className="hit-list">
                    {hitResults.results.map((hit) => (
                        <li key={hit.id}>
                            <div>
                                <Link to={"/hits/" + hit.id}>{hit.title}</Link>
                                <div>{hit.artist}</div>
                                <small>
                                    {hit.year}
                                    {hit.belongs_to
                                        ? ` · ${hit.belongs_to}`
                                        : ""}
                                    {hit.issues?.length
                                        ? ` · ${t("issues")}: ${hit.issues.length}`
                                        : ""}
                                </small>
                            </div>
                            {renderPacksButton(hit)}
                        </li>
                    ))}
                </ul>
            )}
            <Pagination>
                <Pagination.Item
                    disabled={page === 1}
                    onClick={() => goToPage(1)}
                >
                    {t("first")}
                </Pagination.Item>
                <Pagination.Item
                    disabled={page === 1}
                    onClick={() => goToPage(page - 1)}
                >
                    {t("previous")}
                </Pagination.Item>
                {isWide
                    ? Array.from({ length: pageCount }, (_, i) => i).flatMap(
                          (i) => {
                              const pages = []

                              if (
                                  (i < page + PAGE_RANGE &&
                                      i >= page - PAGE_RANGE - 1) ||
                                  PAGE_SKIPS.includes(Math.abs(i - page + 1))
                              )
                                  pages.push(
                                      <Pagination.Item
                                          key={`page-${i + 1}`}
                                          active={i + 1 === page}
                                          activeLabel={t("current")}
                                          onClick={() => goToPage(i + 1)}
                                      >
                                          {i + 1}
                                      </Pagination.Item>,
                                  )

                              if (
                                  i === page + PAGE_RANGE - 1 ||
                                  PAGE_SKIPS.includes(Math.abs(i - page + 1))
                              )
                                  pages.push(
                                      <Pagination.Item
                                          as="div"
                                          key={`page-div-${i + 1}`}
                                      >
                                          ...
                                      </Pagination.Item>,
                                  )

                              return pages
                          },
                      )
                    : null}
                <Pagination.Item
                    disabled={page >= pageCount}
                    onClick={() => goToPage(page + 1)}
                >
                    {t("next")}
                </Pagination.Item>
                <Pagination.Item
                    disabled={page >= pageCount}
                    onClick={() => goToPage(pageCount)}
                >
                    {t("last")}
                </Pagination.Item>
            </Pagination>
            <PacksModal
                selected={packs}
                packs={availablePacks}
                show={showPackFilter}
                onHide={(selected) => {
                    const nextPacksQuery = getPacksQuery(selected)

                    setShowPackFilter(false)
                    updateSearchParams((params) => {
                        params.delete("packs")
                        if (nextPacksQuery?.length === 0)
                            params.set("packs", "")
                        else
                            nextPacksQuery?.forEach((pack) =>
                                params.append("packs", pack),
                            )
                        params.set("p", "1")
                    })
                }}
            />
            <PacksModal
                show={hitWithPacks !== undefined}
                onHide={() => setHitWithPacks(undefined)}
                packs={packsOfHit}
            />
        </>
    )
}
