//! Native `rmcp` ServerHandler + Streamable HTTP Axum router for `sovana-mcp`.

use crate::dossier::ManageDossierParams;
use crate::engine::{
    CastIchingHexagramParams, CastQimenChartParams, CastWesternNatalParams,
    CompareChartsHopBanParams, CompileBaziChartParams, CompileJyotishChartParams,
    CompileZiweiChartParams, ComputeProfectionsParams, ComputeSynastryParams,
    ComputeTransitsParams, ConvertVietnamCalendarParams, FindAuspiciousDatesParams, McpHealthInfo,
    RectifyBirthHourParams, ResolveVietnamLocationParams, SovanaMcpEngine, SweepPastYearsParams,
};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone)]
pub struct SovanaMcpServer {
    pub engine: Arc<SovanaMcpEngine>,
    tool_router: ToolRouter<Self>,
}

fn to_tool_result(tool_name: &str, res: Result<Value, String>) -> CallToolResult {
    match res {
        Ok(val) => CallToolResult::structured(val),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(format!(
            "Error executing {tool_name}: {err}"
        ))]),
    }
}

impl SovanaMcpServer {
    pub fn new(engine: Arc<SovanaMcpEngine>) -> Self {
        Self {
            engine,
            tool_router: Self::tool_router(),
        }
    }

    pub fn tool_names() -> Vec<&'static str> {
        Self::tool_router()
            .list_all()
            .into_iter()
            .map(|t| match t.name.as_ref() {
                "resolve_vietnam_location" => "resolve_vietnam_location",
                "convert_vietnam_calendar" => "convert_vietnam_calendar",
                "compile_ziwei_chart" => "compile_ziwei_chart",
                "compile_bazi_chart" => "compile_bazi_chart",
                "cast_iching_hexagram" => "cast_iching_hexagram",
                "compare_charts_hopban" => "compare_charts_hopban",
                "find_auspicious_dates" => "find_auspicious_dates",
                "sweep_past_years" => "sweep_past_years",
                "rectify_birth_hour" => "rectify_birth_hour",
                "manage_dossier" => "manage_dossier",
                "cast_western_natal" => "cast_western_natal",
                "compute_transits" => "compute_transits",
                "compute_synastry" => "compute_synastry",
                "compute_profections" => "compute_profections",
                "compile_jyotish_chart" => "compile_jyotish_chart",
                "cast_qimen_chart" => "cast_qimen_chart",
                _ => "unknown",
            })
            .collect()
    }
}

#[tool_router(router = tool_router)]
impl SovanaMcpServer {
    #[tool(
        name = "resolve_vietnam_location",
        description = "Resolve any Vietnamese province, district, historical alias, or WGS-84 coordinate with bidirectional 63<->34 province mapping (Resolution 202/2025/QH15), Koppen zone, and historical timezone zone.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn resolve_vietnam_location(
        &self,
        Parameters(params): Parameters<ResolveVietnamLocationParams>,
    ) -> CallToolResult {
        to_tool_result(
            "resolve_vietnam_location",
            self.engine.resolve_vietnam_location(params),
        )
    }

    #[tool(
        name = "convert_vietnam_calendar",
        description = "Deterministic NASA JPL DE440s (1900-2100) solar <-> lunar calendar conversion, Meeus True Solar Time, 24 Solar Terms, historical Vietnam timezones, and VN UTC+7 vs CN UTC+8 divergence check.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn convert_vietnam_calendar(
        &self,
        Parameters(params): Parameters<ConvertVietnamCalendarParams>,
    ) -> CallToolResult {
        to_tool_result(
            "convert_vietnam_calendar",
            self.engine.convert_vietnam_calendar(params),
        )
    }

    #[tool(
        name = "compile_ziwei_chart",
        description = "Compile a deterministic 12-palace Zi Wei Dou Shu chart across Vietnamese Nam Phai, Toan Thu, and Bac Phai Phi Tinh Tu Hoa schools with palace scoring, patterns, Multi-Layer Si Hua, and RFC 8785 SHA-256 digest.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compile_ziwei_chart(
        &self,
        Parameters(params): Parameters<CompileZiweiChartParams>,
    ) -> CallToolResult {
        to_tool_result(
            "compile_ziwei_chart",
            self.engine.compile_ziwei_chart(params),
        )
    }

    #[tool(
        name = "compile_bazi_chart",
        description = "Compile a deterministic Four Pillars (Tu Tru Bat Tu) chart with hidden stems, Ten Gods, quantitative strength bps, 5-element weights, Dai Van cycles, Interactions, Dung Than synthesis, and Dieu Hau.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compile_bazi_chart(
        &self,
        Parameters(params): Parameters<CompileBaziChartParams>,
    ) -> CallToolResult {
        to_tool_result("compile_bazi_chart", self.engine.compile_bazi_chart(params))
    }

    #[tool(
        name = "cast_iching_hexagram",
        description = "Cast a deterministic 64-hexagram Chu Dich reading via Mai Hoa or 6-line Luc Hao with line diagnostics, Phuc Than status, and Dung Than analysis.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cast_iching_hexagram(
        &self,
        Parameters(params): Parameters<CastIchingHexagramParams>,
    ) -> CallToolResult {
        to_tool_result(
            "cast_iching_hexagram",
            self.engine.cast_iching_hexagram(params),
        )
    }

    #[tool(
        name = "compare_charts_hopban",
        description = "Compare two birth charts deterministically (Hop Ban) across Marriage, Business Partnership, and Parent-Child modes with 5-pillar scoring and cross-chart Phi Hoa flights.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compare_charts_hopban(
        &self,
        Parameters(params): Parameters<CompareChartsHopBanParams>,
    ) -> CallToolResult {
        to_tool_result(
            "compare_charts_hopban",
            self.engine.compare_charts_hopban(params),
        )
    }

    #[tool(
        name = "find_auspicious_dates",
        description = "Deterministic personalized electional astrology (Trach Nhat) over NASA JPL DE440s (1900-2100) scoring 12 Truc, 28 Tu, Hoang/Hac Dao, taboos, and personal birth resonance.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn find_auspicious_dates(
        &self,
        Parameters(params): Parameters<FindAuspiciousDatesParams>,
    ) -> CallToolResult {
        to_tool_result(
            "find_auspicious_dates",
            self.engine.find_auspicious_dates(params),
        )
    }

    #[tool(
        name = "sweep_past_years",
        description = "Deterministic multi-year retrodictive and forward sweep (1..15 years) returning Dai Han, Luu Nien, Tieu Han, annual shifts, and Dinh Tap Cuc hits.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn sweep_past_years(
        &self,
        Parameters(params): Parameters<SweepPastYearsParams>,
    ) -> CallToolResult {
        to_tool_result("sweep_past_years", self.engine.sweep_past_years(params))
    }

    #[tool(
        name = "rectify_birth_hour",
        description = "Deterministic 12-candidate Bayesian birth-hour rectification (Dinh Ban) via Shannon entropy maximization across objective retrodictive questions.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn rectify_birth_hour(
        &self,
        Parameters(params): Parameters<RectifyBirthHourParams>,
    ) -> CallToolResult {
        to_tool_result("rectify_birth_hour", self.engine.rectify_birth_hour(params))
    }

    #[tool(
        name = "manage_dossier",
        description = "Opt-in local Destiny Memory JSON store for user profiles, chartSha256 anchors, verified past milestones, and scored predictions. Disabled unless SOVANA_DOSSIER_DIR is explicitly configured.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn manage_dossier(
        &self,
        Parameters(params): Parameters<ManageDossierParams>,
    ) -> CallToolResult {
        to_tool_result("manage_dossier", self.engine.manage_dossier(params))
    }

    #[tool(
        name = "cast_western_natal",
        description = "Compute a deterministic Western natal chart (SVNEPH02 NASA JPL DE440s + Small-Body SPK, 9 house systems with >=66.55 deg Polar Fallback, Tropical & 5 Sidereal ayanamsas, Aspects, Hellenistic Dignities & Lots) with RFC 8785 SHA-256.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cast_western_natal(
        &self,
        Parameters(params): Parameters<CastWesternNatalParams>,
    ) -> CallToolResult {
        to_tool_result("cast_western_natal", self.engine.cast_western_natal(params))
    }

    #[tool(
        name = "compute_transits",
        description = "Compute planetary transits at transitUtcIso over a Western natal chart with house placements and applying/separating natal-to-transit aspects.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compute_transits(
        &self,
        Parameters(params): Parameters<ComputeTransitsParams>,
    ) -> CallToolResult {
        to_tool_result("compute_transits", self.engine.compute_transits(params))
    }

    #[tool(
        name = "compute_synastry",
        description = "Compute dual-chart Western synastry returning both natal charts, inter-chart aspects, and shortest-arc composite midpoints with RFC 8785 SHA-256.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compute_synastry(
        &self,
        Parameters(params): Parameters<ComputeSynastryParams>,
    ) -> CallToolResult {
        to_tool_result("compute_synastry", self.engine.compute_synastry(params))
    }

    #[tool(
        name = "compute_profections",
        description = "Compute Whole-Sign Annual Profection (profected house, sign, Lord of the Year, and activated natal placements) for targetAge.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compute_profections(
        &self,
        Parameters(params): Parameters<ComputeProfectionsParams>,
    ) -> CallToolResult {
        to_tool_result(
            "compute_profections",
            self.engine.compute_profections(params),
        )
    }

    #[tool(
        name = "compile_jyotish_chart",
        description = "Compile a deterministic Jyotish (Vedic astrology) chart using NASA JPL DE440s (SVNEPH02) and Sidereal Lahiri Ayanamsa: D1 Rashi (Whole Sign), 9 Navagrahas, Parashara dignities, 27 Nakshatras & Padas, D9 Navamsa, D10 Dasamsa, and 120-year Vimshottari Dasha with RFC 8785 SHA-256.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn compile_jyotish_chart(
        &self,
        Parameters(params): Parameters<CompileJyotishChartParams>,
    ) -> CallToolResult {
        to_tool_result(
            "compile_jyotish_chart",
            self.engine.compile_jyotish_chart(params),
        )
    }

    #[tool(
        name = "cast_qimen_chart",
        description = "Cast a deterministic Chai Bu (拆補) Thời Gia Chuyển Bàn QiMen Dun Jia (Kỳ Môn Độn Giáp) chart using NASA JPL DE440s 24 Solar Terms: Yang/Yin Dun, Yuan, Ju (1..9), Earth & Heaven Plates, 9 Stars, 8 Gates, 8 Deities, Xun Head, Trực Phù, Trực Sử, Tuần Không, Mã Tinh, and RFC 8785 SHA-256 digest.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn cast_qimen_chart(
        &self,
        Parameters(params): Parameters<CastQimenChartParams>,
    ) -> CallToolResult {
        to_tool_result("cast_qimen_chart", self.engine.cast_qimen_chart(params))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SovanaMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "SOVANA v0.6.0 native Rust MCP server (NASA JPL DE440s, Vietnam bi-temporal GIS, Zi Wei Dou Shu, Bazi, I-Ching, QiMen Dun Jia: cast_qimen_chart, Hop Ban, Trach Nhat, Retrodictive Sweep, Birth-Hour Rectification, opt-in Destiny Memory manage_dossier, Western Astrology: cast_western_natal, compute_transits, compute_synastry, compute_profections, and Jyotish/Vedic Astrology: compile_jyotish_chart).",
        )
    }
}

/// Build an Axum router exposing MCP Streamable HTTP on `/mcp` and health probe on `/health`.
pub fn build_streamable_http_router(engine: Arc<SovanaMcpEngine>) -> axum::Router {
    let service = StreamableHttpService::new(
        move || Ok(SovanaMcpServer::new(Arc::clone(&engine))),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );

    axum::Router::new()
        .nest_service("/mcp", service)
        .route(
            "/health",
            axum::routing::get(|| async {
                axum::Json(McpHealthInfo {
                    status: "ok",
                    server: "sovana-mcp",
                    version: env!("CARGO_PKG_VERSION"),
                })
            }),
        )
}
