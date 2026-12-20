import { useEffect, useId, useMemo, useRef, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { AGENT_CATALOG } from "./agentCatalog";
import { formatCompactCost } from "./costFormat";
import { formatCompactTokenCount } from "./tokenCounterFormat";
import type { UsageDisplayMode } from "./displayPrefs";
import { formatSalaryEarnings } from "./salaryFormat";
import { DEFAULT_SALARY_SETTINGS, type SalarySettings } from "./salarySettings";
import { useSalaryTicker } from "./hooks/useSalaryTicker";
import { resolveIntlLocale } from "./i18n";
import type { ModelRate } from "./pricing";
import { byModelCostUsd } from "./pricing";
import {
  aggregateByAgent,
  buildHeatmapGrid,
  buildTrendGeometry,
  buildTrendSeries,
  dayDisplayTotal,
  formatHeatmapDate,
  HEATMAP_WEEKS,
  heatmapLevel,
  mergeTokenUsageMax,
  maxTokenUsage,
  summarizeHeatmap,
  TOKEN_HISTORY_DAYS,
  tokenAgentColor,
  tokenHistoryDateBounds,
  tokenTotal,
  type AgentSlice,
  type TrendPoint,
} from "./tokenHeatmap";
import {
  getSalaryHistory,
  getTokenHistory,
  type SalaryHistoryResponse,
  type TokenHistoryDay,
  type TokenHistoryResponse,
  type TokenUsage,
} from "./tauri";

const WEEKDAY_LABELS_FALLBACK = ["Mon", "", "Wed", "", "Fri", "", "Sun"];
const EMPTY_USAGE_BY_KEY: Record<string, TokenUsage> = {};

interface AgentDateRange {
  start: string;
  end: string;
}

const AGENT_LABEL: Record<string, string> = {
  ...Object.fromEntries(AGENT_CATALOG.map((agent) => [agent.key, agent.label])),
  other: "Other",
};

interface TokenHeatmapViewProps {
  presentationReady?: boolean;
  todayTokens: TokenUsage;
  todayTokensByModel?: Record<string, TokenUsage>;
  todayTokensByAgent?: Record<string, TokenUsage>;
  displayMode?: UsageDisplayMode;
  pricingRates?: Record<string, ModelRate>;
  salarySettings?: SalarySettings;
}

export function TokenHeatmapView({
  presentationReady = true,
  todayTokens,
  todayTokensByModel = EMPTY_USAGE_BY_KEY,
  todayTokensByAgent = EMPTY_USAGE_BY_KEY,
  displayMode = "tokens",
  pricingRates = {},
  salarySettings,
}: TokenHeatmapViewProps) {
  const { t } = useTranslation("tokens");
  const isSalaryMode = displayMode === "salary";
  const salary = salarySettings ?? DEFAULT_SALARY_SETTINGS;
  const weekdayLabels = (t("heatmap.weekdays", {
    returnObjects: true,
  }) as string[]) ?? WEEKDAY_LABELS_FALLBACK;
  const formatCount = (value: number) => value.toLocaleString(resolveIntlLocale());
  const [history, setHistory] = useState<TokenHistoryResponse | null>(null);
  const [salaryHistory, setSalaryHistory] = useState<SalaryHistoryResponse | null>(null);
  const [hoveredDate, setHoveredDate] = useState<string | null>(null);
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [agentRange, setAgentRange] = useState<AgentDateRange | null>(null);
  const [breakdownMode, setBreakdownMode] = useState<"agent" | "project">("agent");
  const { earliest, latest: todayKey, recentStart } = tokenHistoryDateBounds();
  const { start: rangeStart, end: rangeEnd } = agentRange ?? { start: recentStart, end: todayKey };
  const todaySalaryEarned = useSalaryTicker(salarySettings, isSalaryMode);
  // Defer dense grid/SVG charts until the settings window resize finishes so
  // native frame animation and WebView layout don't fight for the main thread.
  const [chartsReady, setChartsReady] = useState(false);
  const [settled, setSettled] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!presentationReady) {
      setChartsReady(false);
      setSettled(false);
      return;
    }
    setChartsReady(true);
    const settleFrame = requestAnimationFrame(() => setSettled(true));
    return () => {
      cancelAnimationFrame(settleFrame);
    };
  }, [presentationReady]);

  useEffect(() => {
    if (isSalaryMode) return;
    let cancelled = false;
    getTokenHistory(TOKEN_HISTORY_DAYS)
      .then((response) => {
        if (!cancelled) setHistory(response);
      })
      .catch(() => {
        if (!cancelled) {
          setHistory({ timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, days: [] });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [isSalaryMode]);

  useEffect(() => {
    if (!isSalaryMode) return;
    let cancelled = false;
    getSalaryHistory(HEATMAP_WEEKS * 7)
      .then((response) => {
        if (!cancelled) setSalaryHistory(response);
      })
      .catch(() => {
        if (!cancelled) {
          setSalaryHistory({ timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, days: [] });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [isSalaryMode]);

  useEffect(() => {
    if (!chartsReady) return;
    const el = scrollRef.current;
    if (!el) return;
    el.scrollLeft = el.scrollWidth;
  }, [history, chartsReady]);

  const days = useMemo<TokenHistoryDay[]>(() => {
    if (isSalaryMode) {
      // In salary mode the per-day values come from the salary history map,
      // so the token-shaped entries only need to carry dates.
      const salaryDays = salaryHistory?.days ?? [];
      const dateKeys =
        salaryDays.length > 0
          ? salaryDays.map((day) => day.date)
          : [todayKey];
      return dateKeys.map((date) => ({
        date,
        inputTokens: 0,
        outputTokens: 0,
        cacheReadTokens: 0,
        cacheCreationTokens: 0,
        byAgent: {},
        byModel: {},
        byProject: {},
        byProjectModel: {},
      }));
    }
    const base = history?.days ?? [];
    const today = base.find((day) => day.date === todayKey);
    const liveDay: TokenHistoryDay = {
      date: todayKey,
      ...(today ? maxTokenUsage(today, todayTokens) : todayTokens),
      byAgent: mergeTokenUsageMax(today?.byAgent, todayTokensByAgent),
      byModel: mergeTokenUsageMax(today?.byModel, todayTokensByModel),
      byProject: today?.byProject ?? {},
      byProjectModel: today?.byProjectModel ?? {},
    };
    return today
      ? base.map((day) => day.date === todayKey ? liveDay : day)
      : [...base, liveDay];
  }, [isSalaryMode, salaryHistory, history, todayKey, todayTokens, todayTokensByAgent, todayTokensByModel]);

  const salaryByDate = useMemo(() => {
    if (!isSalaryMode) return undefined;
    const map: Record<string, number> = {};
    for (const day of salaryHistory?.days ?? []) {
      map[day.date] = day.amount;
    }
    // Quantize the live value so the grid/series memos rebuild at ~0.1
    // granularity instead of on every ticker step; the today stat shows the
    // raw live amount directly.
    map[todayKey] = Math.max(map[todayKey] ?? 0, Math.round(todaySalaryEarned * 10) / 10);
    return map;
  }, [isSalaryMode, salaryHistory, todaySalaryEarned, todayKey]);

  const grid = useMemo(
    () =>
      chartsReady
        ? buildHeatmapGrid(days, HEATMAP_WEEKS, displayMode, pricingRates, salaryByDate)
        : null,
    [chartsReady, days, displayMode, pricingRates, salaryByDate],
  );
  const summary = useMemo(
    () => summarizeHeatmap(days.slice(-HEATMAP_WEEKS * 7), displayMode, pricingRates, salaryByDate),
    [days, displayMode, pricingRates, salaryByDate],
  );
  const agentSlices = useMemo(() => {
    if (!chartsReady || isSalaryMode) return [];
    const start = selectedDate ?? rangeStart;
    const end = selectedDate ?? rangeEnd;
    const rangeDays = days.filter(({ date }) => date >= start && date <= end);
    return aggregateByAgent(rangeDays, displayMode, pricingRates);
  }, [chartsReady, isSalaryMode, days, displayMode, pricingRates, rangeStart, rangeEnd, selectedDate]);
  const projectSlices = useMemo(() => {
    if (!chartsReady || isSalaryMode || breakdownMode !== "project") return [];
    const start = selectedDate ?? rangeStart;
    const end = selectedDate ?? rangeEnd;
    const rangeDays = days.filter(({ date }) => date >= start && date <= end);
    const totals = new Map<string, number>();
    for (const day of rangeDays) {
      if (displayMode === "cost") {
        for (const [project, models] of Object.entries(day.byProjectModel ?? {})) {
          totals.set(project, (totals.get(project) ?? 0) + byModelCostUsd(models, pricingRates));
        }
      } else {
        for (const [project, usage] of Object.entries(day.byProject ?? {})) {
          totals.set(project, (totals.get(project) ?? 0) + tokenTotal(usage));
        }
      }
    }
    const items = [...totals.entries()]
      .filter(([, total]) => total > 0)
      .sort((a, b) => b[1] - a[1]);
    const grandTotal = items.reduce((sum, [, total]) => sum + total, 0);
    return items.map(([project, total]) => ({
      project,
      label: project.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || project,
      total,
      ratio: grandTotal > 0 ? total / grandTotal : 0,
    }));
  }, [chartsReady, isSalaryMode, breakdownMode, days, displayMode, pricingRates, rangeStart, rangeEnd, selectedDate]);
  const trendSeries = useMemo(
    () =>
      chartsReady
        ? buildTrendSeries(days, 30, displayMode, pricingRates, salaryByDate)
        : [],
    [chartsReady, days, displayMode, pricingRates, salaryByDate],
  );
  const hoveredCell =
    !grid || hoveredDate === null
      ? null
      : grid.rows.flat().find((cell) => cell.date === hoveredDate && cell.inRange) ?? null;
  const hasHistory = days.some(
    (day) => dayDisplayTotal(day, displayMode, pricingRates, salaryByDate) > 0,
  );
  const hasUnpricedHistory =
    displayMode === "cost" &&
    days.some((day) => tokenTotal(day) > 0 && byModelCostUsd(day.byModel, pricingRates) === 0);

  const formatSummaryValue = (value: number) =>
    displayMode === "cost"
      ? formatCompactCost(value, 0, value)
      : displayMode === "salary"
        ? formatSalaryEarnings(value, salary.currency, 0, value)
        : formatCompactTokenCount(value, value >= 1_000 ? 1 : 0, value);

  function changeAgentRange(start: string, end: string) {
    if (start < earliest || start > end || end > todayKey) return;
    setAgentRange({ start, end });
    setSelectedDate(null);
  }

  return (
    <div className="settings-view" data-no-drag>
      <div className={`token-heatmap-view${settled ? " is-settled" : ""}`}>
        <div className="token-heatmap-top">
          {hasUnpricedHistory ? (
            <p className="token-heatmap-empty">{t("heatmap.unpricedHistory")}</p>
          ) : null}

          <div className="token-heatmap-summary">
            <div className="token-heatmap-stat">
              <span className="token-heatmap-stat-label">{t("heatmap.today")}</span>
              <span className="token-heatmap-stat-value">
                {formatSummaryValue(isSalaryMode ? todaySalaryEarned : summary.today)}
              </span>
            </div>
            <div className="token-heatmap-stat">
              <span className="token-heatmap-stat-label">{t("heatmap.sevenDay")}</span>
              <span className="token-heatmap-stat-value">
                {formatSummaryValue(summary.sevenDay)}
              </span>
            </div>
            <div className="token-heatmap-stat">
              <span className="token-heatmap-stat-label">{t("heatmap.bestDay")}</span>
              <span className="token-heatmap-stat-value">
                {summary.best.total > 0 ? formatSummaryValue(summary.best.total) : "—"}
              </span>
            </div>
          </div>

          {!hasHistory ? (
            <p className="token-heatmap-empty">
              {isSalaryMode ? t("heatmap.salaryRecordingStarts") : t("heatmap.recordingStarts")}
            </p>
          ) : null}

          {chartsReady && grid ? (
            <>
              <div className="token-heatmap-scroll" ref={scrollRef}>
                <div className="token-heatmap-grid-wrap">
                  <div className="token-heatmap-weekdays" aria-hidden="true">
                    {weekdayLabels.map((label, index) => (
                      <span key={`${label}-${index}`} className="token-heatmap-weekday">
                        {label}
                      </span>
                    ))}
                  </div>
                  <div
                    className="token-heatmap-grid"
                    role="grid"
                    aria-label={
                      displayMode === "cost"
                        ? t("heatmap.dailyCostActivity")
                        : displayMode === "salary"
                          ? t("heatmap.dailySalaryActivity")
                          : t("heatmap.dailyTokenActivity")
                    }
                  >
                    {grid.rows[0].map((_, weekIndex) => (
                      <div key={weekIndex} className="token-heatmap-week" role="row">
                        {grid.rows.map((row, rowIndex) => {
                          const cell = row[weekIndex];
                          const level = cell.inRange
                            ? heatmapLevel(cell.total, grid.maxTotal)
                            : 0;
                          const isToday = cell.date === todayKey;
                          const isSelected = !isSalaryMode && cell.date === selectedDate;
                          return (
                            <button
                              key={`${cell.date}-${rowIndex}`}
                              type="button"
                              className={`token-heatmap-cell is-level-${level}${cell.inRange ? "" : " is-outside"}${isToday ? " is-today" : ""}${isSelected ? " is-selected" : ""}`}
                              style={
                                {
                                  "--heat-row": rowIndex,
                                  "--heat-col": weekIndex,
                                  "--heatmap-cell-color": cell.agentColor,
                                } as CSSProperties
                              }
                              role="gridcell"
                              aria-selected={isSalaryMode ? undefined : isSelected}
                              aria-label={
                                displayMode === "cost"
                                  ? t("heatmap.cellCost", {
                                      date: formatHeatmapDate(cell.date),
                                      amount: formatCompactCost(cell.total, 0, cell.total),
                                    })
                                  : displayMode === "salary"
                                    ? t("heatmap.cellSalary", {
                                        date: formatHeatmapDate(cell.date),
                                        amount: formatSalaryEarnings(
                                          cell.total,
                                          salary.currency,
                                          0,
                                          cell.total,
                                        ),
                                      })
                                    : t("heatmap.cellTokens", {
                                        date: formatHeatmapDate(cell.date),
                                        count: formatCount(cell.total),
                                      })
                              }
                              disabled={!cell.inRange}
                              onClick={isSalaryMode ? undefined : () => {
                                setSelectedDate(isSelected ? null : cell.date);
                              }}
                              onMouseEnter={() => setHoveredDate(cell.date)}
                              onMouseLeave={() => setHoveredDate(null)}
                              onFocus={() => setHoveredDate(cell.date)}
                              onBlur={() => setHoveredDate(null)}
                            />
                          );
                        })}
                      </div>
                    ))}
                  </div>
                </div>
              </div>

              <div className="token-heatmap-footer">
                <div className="token-heatmap-legend" aria-hidden="true">
                  <span>{t("heatmap.less")}</span>
                  <span className="token-heatmap-cell is-level-0" />
                  <span className="token-heatmap-cell is-level-1" />
                  <span className="token-heatmap-cell is-level-2" />
                  <span className="token-heatmap-cell is-level-3" />
                  <span className="token-heatmap-cell is-level-4" />
                  <span>{t("heatmap.more")}</span>
                </div>
                {hoveredCell ? (
                  <div className="token-heatmap-tooltip" role="status">
                    <span className="token-heatmap-tooltip-date">
                      {formatHeatmapDate(hoveredCell.date)}
                    </span>
                    <span className="token-heatmap-tooltip-total">
                      {displayMode === "cost"
                        ? formatCompactCost(hoveredCell.total, 0, hoveredCell.total)
                        : displayMode === "salary"
                          ? t("heatmap.tooltipSalary", {
                              amount: formatSalaryEarnings(
                                hoveredCell.total,
                                salary.currency,
                                0,
                                hoveredCell.total,
                              ),
                            })
                          : t("heatmap.tooltipTokens", {
                              count: formatCount(hoveredCell.total),
                            })}
                    </span>
                    {displayMode === "tokens" ? (
                      <span className="token-heatmap-tooltip-detail">
                        {t("counter.tooltipIn", {
                          count: formatCount(hoveredCell.usage.inputTokens),
                        })}{" "}
                        ·{" "}
                        {t("counter.tooltipOut", {
                          count: formatCount(hoveredCell.usage.outputTokens),
                        })}
                      </span>
                    ) : displayMode === "salary" ? (
                      <span className="token-heatmap-tooltip-detail">
                        {t("heatmap.salaryRecordedNote")}
                      </span>
                    ) : (
                      <span className="token-heatmap-tooltip-detail">
                        {t("heatmap.pricedFromMetadata")}
                      </span>
                    )}
                    {Object.keys(hoveredCell.byAgent).length > 0 ? (
                      <span className="token-heatmap-tooltip-agents">
                        {Object.entries(hoveredCell.byAgent).map(([agent, usage]) => (
                          <span
                            key={agent}
                            className="token-heatmap-agent-dot"
                            style={{ backgroundColor: tokenAgentColor(agent) }}
                            title={`${AGENT_LABEL[agent] ?? agent}: ${formatCount(tokenTotal(usage))}`}
                          />
                        ))}
                      </span>
                    ) : null}
                  </div>
                ) : (
                  <span className="token-heatmap-timezone">
                    {history?.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone}
                  </span>
                )}
              </div>
            </>
          ) : (
            <div className="token-heatmap-placeholder" aria-hidden="true" />
          )}
        </div>

        {chartsReady ? (
          <div className="token-heatmap-charts">
            {isSalaryMode ? null : (
              <section className="token-heatmap-section token-heatmap-section--agents" aria-label={t("heatmap.agentBreakdown")}>
                <div className="token-heatmap-section-header">
                  <span className="token-heatmap-section-label">{t("heatmap.agentBreakdown")}</span>
                  <button
                    type="button"
                    className="token-heatmap-range-button"
                    onClick={() => {
                      setAgentRange(null);
                      setSelectedDate(null);
                    }}
                  >
                    {t("heatmap.lastThreeMonths")}
                  </button>
                </div>
                <div className="settings-segmented token-heatmap-breakdown-toggle" role="group">
                  <button
                    type="button"
                    className={`settings-segment${breakdownMode === "agent" ? " is-active" : ""}`}
                    onClick={() => setBreakdownMode("agent")}
                  >
                    {t("heatmap.breakdownByAgent")}
                  </button>
                  <button
                    type="button"
                    className={`settings-segment${breakdownMode === "project" ? " is-active" : ""}`}
                    onClick={() => setBreakdownMode("project")}
                  >
                    {t("heatmap.breakdownByProject")}
                  </button>
                </div>
                <div className="token-heatmap-date-range">
                  <label>
                    {t("heatmap.startDate")}
                    <input
                      type="date"
                      value={rangeStart}
                      min={earliest}
                      max={rangeEnd}
                      onChange={(event) => changeAgentRange(event.currentTarget.value, rangeEnd)}
                    />
                  </label>
                  <label>
                    {t("heatmap.endDate")}
                    <input
                      type="date"
                      value={rangeEnd}
                      min={rangeStart}
                      max={todayKey}
                      onChange={(event) => changeAgentRange(rangeStart, event.currentTarget.value)}
                    />
                  </label>
                </div>
                {selectedDate ? (
                  <div className="token-heatmap-section-header token-heatmap-selected-day">
                    <span aria-live="polite">{formatHeatmapDate(selectedDate)}</span>
                    <button type="button" className="token-heatmap-range-button" onClick={() => setSelectedDate(null)}>
                      {t("heatmap.backToRange")}
                    </button>
                  </div>
                ) : null}
                {breakdownMode === "agent" ? (
                  <AgentDonutChart slices={agentSlices} displayMode={displayMode} />
                ) : projectSlices.length === 0 ? (
                  <p className="token-heatmap-empty">{t("heatmap.noProjectData")}</p>
                ) : (
                  <div className="token-heatmap-project-list">
                    {projectSlices.map((slice) => (
                      <div key={slice.project} className="token-heatmap-project-row" title={slice.project}>
                        <span className="token-heatmap-project-name">{slice.label}</span>
                        <div className="token-heatmap-project-bar-wrap">
                          <div
                            className="token-heatmap-project-bar"
                            style={{ width: `${Math.max(4, Math.round(slice.ratio * 100))}%` }}
                          />
                        </div>
                        <span className="token-heatmap-project-value">
                          {formatSummaryValue(slice.total)}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            )}
            <TrendLineChart
              series={trendSeries}
              displayMode={displayMode}
              salaryCurrency={salary.currency}
            />
          </div>
        ) : (
          <div className="token-heatmap-charts token-heatmap-charts--pending" aria-hidden="true" />
        )}
      </div>
    </div>
  );
}

/* ── Agent donut chart ─────────────────────────────────────────── */

const DONUT_SIZE = 120;
const DONUT_STROKE = 12;
const DONUT_RADIUS = (DONUT_SIZE - DONUT_STROKE) / 2;
const DONUT_CIRCUMFERENCE = 2 * Math.PI * DONUT_RADIUS;

function AgentDonutChart({
  slices,
  displayMode,
}: {
  slices: AgentSlice[];
  displayMode: UsageDisplayMode;
}) {
  const { t } = useTranslation("tokens");
  const hasData = slices.length > 0;
  const total = slices.reduce((sum, slice) => sum + slice.total, 0);
  const formattedTotal = displayMode === "cost"
    ? formatCompactCost(total, 0, total)
    : formatCompactTokenCount(total, total >= 1_000 ? 1 : 0, total);

  let offset = 0;
  // Stable angular order lets arcs resize smoothly as the ranked legend changes.
  const arcs = [...slices].sort((a, b) => a.agent.localeCompare(b.agent)).map((slice) => {
    const dash = slice.ratio * DONUT_CIRCUMFERENCE;
    const gap = DONUT_CIRCUMFERENCE - dash;
    const arc = {
      agent: slice.agent,
      color: tokenAgentColor(slice.agent),
      dashArray: `${dash} ${gap}`,
      dashOffset: -offset,
    };
    offset += dash;
    return arc;
  });

  return (
    <div className="token-heatmap-agents">
      <svg
        className="token-heatmap-donut"
        viewBox={`0 0 ${DONUT_SIZE} ${DONUT_SIZE}`}
        style={{ "--donut-length": DONUT_CIRCUMFERENCE } as CSSProperties}
        role={hasData ? "img" : undefined}
        aria-label={hasData ? t("heatmap.agentTotal", { total: formattedTotal }) : undefined}
        aria-hidden={!hasData}
      >
        <circle
          cx={DONUT_SIZE / 2}
          cy={DONUT_SIZE / 2}
          r={DONUT_RADIUS}
          fill="none"
          stroke="rgba(255,255,255,0.08)"
          strokeWidth={DONUT_STROKE}
        />
        {hasData &&
          arcs.map((arc) => (
            <circle
              key={arc.agent}
              className="token-heatmap-donut-arc"
              cx={DONUT_SIZE / 2}
              cy={DONUT_SIZE / 2}
              r={DONUT_RADIUS}
              fill="none"
              stroke={arc.color}
              strokeWidth={DONUT_STROKE}
              style={{ strokeDasharray: arc.dashArray, strokeDashoffset: arc.dashOffset }}
              strokeLinecap="butt"
              transform={`rotate(-90 ${DONUT_SIZE / 2} ${DONUT_SIZE / 2})`}
            />
          ))}
        {hasData ? (
          <text
            key={formattedTotal}
            className="token-heatmap-donut-total"
            x={DONUT_SIZE / 2}
            y={DONUT_SIZE / 2}
            textAnchor="middle"
            dominantBaseline="central"
          >
            {formattedTotal}
          </text>
        ) : null}
      </svg>
      <div className="token-heatmap-agent-legend" tabIndex={hasData ? 0 : undefined}>
        {hasData ? (
          slices.map((slice) => (
            <div key={slice.agent} className="token-heatmap-agent-row">
              <span
                className="token-heatmap-agent-swatch"
                style={{ background: tokenAgentColor(slice.agent) }}
              />
              <span className="token-heatmap-agent-name">
                {AGENT_LABEL[slice.agent] ?? slice.agent}
              </span>
              <span className="token-heatmap-agent-pct">
                {Math.round(slice.ratio * 100)}%
              </span>
              <span className="token-heatmap-agent-total">
                {displayMode === "cost"
                  ? formatCompactCost(slice.total, 0, slice.total)
                  : formatCompactTokenCount(
                      slice.total,
                      slice.total >= 1_000 ? 1 : 0,
                      slice.total,
                    )}
              </span>
            </div>
          ))
        ) : (
          <span className="token-heatmap-no-data">{t("heatmap.noAgentData")}</span>
        )}
      </div>
    </div>
  );
}

/* ── Trend line chart ──────────────────────────────────────────── */

const TREND_HEIGHT = 140;
const TREND_PAD = { top: 10, right: 10, bottom: 8, left: 10 };

function TrendLineChart({
  series,
  displayMode,
  salaryCurrency = "¥",
}: {
  series: TrendPoint[];
  displayMode: UsageDisplayMode;
  salaryCurrency?: SalarySettings["currency"];
}) {
  const { t } = useTranslation("tokens");
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, "");
  const gradientId = `trend-fill-${id}`;
  const lineGradientId = `trend-stroke-${id}`;
  const [hoverIndex, setHoverIndex] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const [viewSize, setViewSize] = useState({ width: 320, height: TREND_HEIGHT });

  const hasData = series.some((p) => p.total > 0);
  const geometry = useMemo(
    () =>
      buildTrendGeometry(
        series.map((point) => point.total),
        viewSize.width,
        viewSize.height,
        TREND_PAD,
      ),
    [series, viewSize.height, viewSize.width],
  );

  useEffect(() => {
    const el = svgRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (!rect) return;
      const width = Math.max(1, rect.width);
      const height = Math.max(1, rect.height);
      setViewSize((prev) =>
        prev.width === width && prev.height === height ? prev : { width, height },
      );
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [hasData]);

  const firstLabel = series.length > 0 ? formatShortDate(series[0].date) : "";
  const lastLabel = series.length > 0 ? formatShortDate(series[series.length - 1].date) : "";

  const hovered = hoverIndex !== null ? series[hoverIndex] : null;
  const hoverPoint = hoverIndex !== null ? geometry.points[hoverIndex] : null;
  const latestPoint = geometry.points[geometry.points.length - 1];
  const hoverValue =
    hovered == null
      ? null
      : displayMode === "cost"
        ? formatCompactCost(hovered.total, 0, hovered.total)
        : displayMode === "salary"
          ? formatSalaryEarnings(hovered.total, salaryCurrency, 0, hovered.total)
          : hovered.total.toLocaleString(resolveIntlLocale());

  const gridYs = [
    TREND_PAD.top,
    TREND_PAD.top + (viewSize.height - TREND_PAD.top - TREND_PAD.bottom) / 2,
    viewSize.height - TREND_PAD.bottom,
  ];
  const plotLeft = TREND_PAD.left;
  const plotRight = viewSize.width - TREND_PAD.right;

  return (
    <div className="token-heatmap-section token-heatmap-section--trend">
      <div className="token-heatmap-section-header">
        <span className="token-heatmap-section-label">{t("heatmap.trend30Day")}</span>
        {hovered && hoverValue ? (
          <span className="token-heatmap-trend-hover">
            {formatShortDate(hovered.date)} · {hoverValue}
          </span>
        ) : null}
      </div>
      {!hasData ? (
        <span className="token-heatmap-no-data">{t("heatmap.noUsage30Days")}</span>
      ) : (
        <svg
          ref={svgRef}
          className="token-heatmap-trend-svg"
          viewBox={`0 0 ${viewSize.width} ${viewSize.height}`}
          preserveAspectRatio="none"
          onPointerLeave={() => setHoverIndex(null)}
        >
          <defs>
            <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={tokenAgentColor("antigravity")} stopOpacity="0.34" />
              <stop offset="100%" stopColor={tokenAgentColor("antigravity")} stopOpacity="0" />
            </linearGradient>
            <linearGradient id={lineGradientId} x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor={tokenAgentColor("antigravity")} />
              <stop offset="100%" stopColor={tokenAgentColor("codex")} />
            </linearGradient>
          </defs>
          {gridYs.map((y) => (
            <line
              key={y}
              className="token-heatmap-trend-grid"
              x1={plotLeft}
              x2={plotRight}
              y1={y}
              y2={y}
            />
          ))}
          <g className="token-heatmap-trend-plot">
            <path d={geometry.areaPath} fill={`url(#${gradientId})`} />
            <path className="token-heatmap-trend-line" d={geometry.linePath} fill="none" stroke={`url(#${lineGradientId})`} />
            {latestPoint ? (
              <circle fill={tokenAgentColor("codex")} cx={latestPoint.x} cy={latestPoint.y} r={3} />
            ) : null}
          </g>
          <rect
            x={plotLeft}
            width={Math.max(1, plotRight - plotLeft)}
            height={viewSize.height}
            fill="transparent"
            onPointerMove={(event) => {
              const bounds = event.currentTarget.getBoundingClientRect();
              const progress = Math.max(0, Math.min(1, (event.clientX - bounds.left) / Math.max(1, bounds.width)));
              setHoverIndex(Math.round(progress * (series.length - 1)));
            }}
          />
          {hoverPoint ? (
            <>
              <line
                className="token-heatmap-trend-hover-rule"
                y1={TREND_PAD.top}
                y2={viewSize.height - TREND_PAD.bottom}
                style={{ transform: `translateX(${hoverPoint.x}px)` }}
              />
              <g className="token-heatmap-trend-hover-marker" style={{ transform: `translate(${hoverPoint.x}px, ${hoverPoint.y}px)` }}>
                <circle className="token-heatmap-trend-hover-halo" r="7" />
                <circle className="token-heatmap-trend-hover-dot" r="3.5" />
              </g>
            </>
          ) : null}
        </svg>
      )}
      <div className="token-heatmap-trend-axis">
        <span>{firstLabel}</span>
        <span>{lastLabel}</span>
      </div>
    </div>
  );
}

function formatShortDate(dateKey: string): string {
  const [year, month, day] = dateKey.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  return date.toLocaleDateString(resolveIntlLocale(), { month: "short", day: "numeric" });
}
