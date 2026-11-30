//! Browser endpoints of Service, Ingress and Gateway API objects for the detail drawer (`05-05`, `F-02`).
//!
//! Endpoints are computed from typed objects (`k8s_openapi` [`Service`] and
//! [`IngressSpec`], and serde views of the Gateway API `Gateway` / `HTTPRoute`
//! specs), never from YAML text. Each URL is run through
//! [`crate::browser::validate_browser_url`]; URLs that would be rejected at launch
//! (wildcard hosts, IP hosts) are kept as non-openable entries so the UI can show
//! them without a dead button.
//!
//! For `LoadBalancer` services, `status.loadBalancer.ingress` entries with IP addresses
//! remain non-openable entries (shown in the drawer and copyable, but not directly
//! launched in the desktop browser), matching the security posture of [`crate::browser`].

use std::collections::HashSet;

use k8s_openapi::api::core::v1::Service;
use k8s_openapi::api::networking::v1::IngressSpec;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::ResourceEndpoint;
use crate::browser::{audit_safe_input, validate_browser_url};

/// Maximum number of endpoints returned per object.
pub const MAX_ENDPOINTS: usize = 50;

const GATEWAY_API_GROUP: &str = "gateway.networking.k8s.io";

/// Endpoints for `value` (the object's JSON) and whether the list was capped.
///
/// Resolves scheme and port for `HTTPRoute` objects against any matching parent
/// `Gateway` listeners provided in `parents`. If `parents` is empty or no parent
/// matches, HTTPRoute falls back to `http`.
///
/// Returns an empty list for kinds other than Service, Ingress, Gateway and HTTPRoute.
pub fn resource_endpoints_with_gateways(
    kind: &str,
    value: &Value,
    parents: &[GatewayListeners],
) -> (Vec<ResourceEndpoint>, bool) {
    let mut out = Collector::default();
    let spec = value.get("spec").cloned().unwrap_or(Value::Null);
    let object_kind = value.get("kind").and_then(Value::as_str).unwrap_or(kind);
    let group = value
        .get("apiVersion")
        .and_then(Value::as_str)
        .and_then(|v| v.split_once('/').map(|(g, _)| g));
    let is_gateway_api = group.is_none_or(|g| g == GATEWAY_API_GROUP);
    let is_core = group.is_none_or(|g| g.is_empty() || g == "core");

    let is_service = is_core
        && value
            .get("kind")
            .and_then(Value::as_str)
            .is_none_or(|k| k.eq_ignore_ascii_case("Service"))
        && (object_kind.eq_ignore_ascii_case("Service")
            || object_kind.eq_ignore_ascii_case("services")
            || kind.eq_ignore_ascii_case("services"));
    let is_ingress =
        object_kind.eq_ignore_ascii_case("Ingress") || kind.eq_ignore_ascii_case("ingresses");
    let is_gateway = is_gateway_api
        && (object_kind.eq_ignore_ascii_case("Gateway")
            || object_kind.eq_ignore_ascii_case("gateways")
            || kind.eq_ignore_ascii_case("gateways"));
    let is_http_route = is_gateway_api
        && (object_kind.eq_ignore_ascii_case("HTTPRoute")
            || object_kind.eq_ignore_ascii_case("httproutes")
            || kind.eq_ignore_ascii_case("httproutes"));

    if is_service {
        if let Ok(svc) = serde_json::from_value::<Service>(value.clone()) {
            service_endpoints(&svc, &mut out);
        }
    } else if is_ingress {
        if let Ok(spec) = serde_json::from_value::<IngressSpec>(spec) {
            ingress_endpoints(&spec, &mut out);
        }
    } else if is_gateway {
        if let Ok(spec) = serde_json::from_value::<GatewaySpec>(spec) {
            gateway_endpoints(&spec, &mut out);
        }
    } else if is_http_route
        && let Ok(mut route_spec) = serde_json::from_value::<HttpRouteSpec>(spec)
    {
        if route_spec.namespace.is_none() {
            route_spec.namespace = value
                .get("metadata")
                .and_then(|m| m.get("namespace"))
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        collect_http_route_endpoints_with_gateways(&route_spec, parents, &mut out);
    }

    out.finish()
}

/// Endpoints for `value` (the object's JSON) and whether the list was capped.
///
/// Returns an empty list for kinds other than Service, Ingress, Gateway and HTTPRoute.
pub fn resource_endpoints(kind: &str, value: &Value) -> (Vec<ResourceEndpoint>, bool) {
    resource_endpoints_with_gateways(kind, value, &[])
}

#[derive(Default)]
struct Collector {
    items: Vec<ResourceEndpoint>,
    seen: HashSet<String>,
    truncated: bool,
}

impl Collector {
    fn push(&mut self, scheme: &str, host: &str, port: Option<u16>, path: &str, source: String) {
        if self.truncated {
            return;
        }
        let default_port = if scheme == "https" { 443 } else { 80 };
        let port = port
            .filter(|p| *p != default_port)
            .map(|p| format!(":{p}"))
            .unwrap_or_default();
        let raw = format!("{scheme}://{host}{port}{path}");
        let (url, openable) = match validate_browser_url(&raw) {
            Ok(parsed) => (parsed.as_str().to_owned(), true),
            Err(_) => (audit_safe_input(&raw), false),
        };
        if !self.seen.insert(url.clone()) {
            return;
        }
        if self.items.len() == MAX_ENDPOINTS {
            self.truncated = true;
            return;
        }
        self.items.push(ResourceEndpoint {
            url,
            openable,
            source,
        });
    }

    fn finish(self) -> (Vec<ResourceEndpoint>, bool) {
        (self.items, self.truncated)
    }
}

/// A literal URL path, or `None` for paths that are patterns (regex, empty).
fn literal_path(path: Option<&str>) -> Option<&str> {
    let path = path.unwrap_or("/");
    let literal = path.starts_with('/')
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '.' | '_' | '~' | '%'));
    literal.then_some(path)
}

fn service_endpoints(service: &Service, out: &mut Collector) {
    let Some(spec) = service.spec.as_ref() else {
        return;
    };
    if !spec
        .type_
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("LoadBalancer"))
    {
        return;
    }
    let Some(ingresses) = service
        .status
        .as_ref()
        .and_then(|s| s.load_balancer.as_ref())
        .and_then(|lb| lb.ingress.as_ref())
    else {
        return;
    };
    let Some(ports) = spec.ports.as_ref() else {
        return;
    };

    for ingress in ingresses {
        let host = ingress
            .hostname
            .as_deref()
            .filter(|h| !h.is_empty())
            .or_else(|| ingress.ip.as_deref().filter(|ip| !ip.is_empty()));
        let Some(host) = host else {
            continue;
        };

        for port in ports {
            let is_tcp = port
                .protocol
                .as_deref()
                .is_none_or(|p| p.eq_ignore_ascii_case("TCP"));
            if !is_tcp {
                continue;
            }

            let Ok(port_num) = u16::try_from(port.port) else {
                continue;
            };
            if port_num == 0 {
                continue;
            }

            let is_https = port_num == 443
                || port_num == 8443
                || port
                    .name
                    .as_deref()
                    .is_some_and(|n| n.to_ascii_lowercase().contains("https"))
                || port
                    .app_protocol
                    .as_deref()
                    .is_some_and(|p| p.to_ascii_lowercase().contains("https"));
            let scheme = if is_https { "https" } else { "http" };

            let source = match port.name.as_deref().filter(|n| !n.is_empty()) {
                Some(name) => format!("loadBalancer {host} port {name}"),
                None => format!("loadBalancer {host} port {port_num}"),
            };

            let ipv6_buf;
            let host_for_url = if host.contains(':') && !host.starts_with('[') {
                ipv6_buf = format!("[{host}]");
                &ipv6_buf
            } else {
                host
            };

            out.push(scheme, host_for_url, Some(port_num), "/", source);
        }
    }
}

fn ingress_endpoints(spec: &IngressSpec, out: &mut Collector) {
    let tls_hosts: HashSet<&str> = spec
        .tls
        .iter()
        .flatten()
        .flat_map(|tls| tls.hosts.iter().flatten())
        .map(String::as_str)
        .collect();

    for rule in spec.rules.iter().flatten() {
        // Hostless rules match any host; there is no URL to open without the LB address.
        let Some(host) = rule.host.as_deref().filter(|h| !h.is_empty()) else {
            continue;
        };
        let scheme = if tls_hosts.contains(host) {
            "https"
        } else {
            "http"
        };
        let source = format!("rule {host}");
        let paths = rule.http.as_ref().map(|http| http.paths.as_slice());
        match paths {
            Some(paths) if !paths.is_empty() => {
                for p in paths {
                    let path = literal_path(p.path.as_deref()).unwrap_or("/");
                    out.push(scheme, host, None, path, source.clone());
                }
            }
            _ => out.push(scheme, host, None, "/", source),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewaySpec {
    #[serde(default)]
    pub listeners: Vec<GatewayListener>,
}

/// Resolved listeners for a parent Gateway resource (`F-03`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayListeners {
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub listeners: Vec<GatewayListener>,
}

impl GatewayListeners {
    /// Creates a new `GatewayListeners` container.
    pub fn new(
        namespace: impl Into<String>,
        name: impl Into<String>,
        listeners: Vec<GatewayListener>,
    ) -> Self {
        Self {
            namespace: namespace.into(),
            name: name.into(),
            listeners,
        }
    }

    /// Extracts `GatewayListeners` from a Gateway [`kube::api::DynamicObject`].
    pub fn from_dynamic_object(
        obj: &kube::api::DynamicObject,
        fallback_ns: &str,
        fallback_name: &str,
    ) -> Option<Self> {
        let name = obj
            .metadata
            .name
            .clone()
            .unwrap_or_else(|| fallback_name.to_owned());
        let namespace = obj
            .metadata
            .namespace
            .clone()
            .unwrap_or_else(|| fallback_ns.to_owned());
        let spec_val = obj.data.get("spec")?;
        let spec: GatewaySpec = serde_json::from_value(spec_val.clone()).ok()?;
        Some(Self {
            namespace,
            name,
            listeners: spec.listeners,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayListener {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub port: Option<i64>,
    #[serde(default)]
    pub protocol: String,
}

impl GatewayListener {
    /// Creates a new `GatewayListener`.
    pub fn new(
        name: impl Into<String>,
        protocol: impl Into<String>,
        port: Option<i64>,
        hostname: Option<impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            protocol: protocol.into(),
            port,
            hostname: hostname.map(Into::into),
        }
    }
}

fn gateway_endpoints(spec: &GatewaySpec, out: &mut Collector) {
    for listener in &spec.listeners {
        let Some(host) = listener.hostname.as_deref().filter(|h| !h.is_empty()) else {
            continue;
        };
        let scheme = match listener.protocol.to_ascii_uppercase().as_str() {
            "HTTP" => "http",
            "HTTPS" | "TLS" => "https",
            _ => continue,
        };
        let port = listener.port.and_then(|p| u16::try_from(p).ok());
        out.push(
            scheme,
            host,
            port,
            "/",
            format!("listener {}", listener.name),
        );
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRouteSpec {
    /// Target route namespace (defaults to "default" if omitted).
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub hostnames: Vec<String>,
    #[serde(default)]
    pub rules: Vec<HttpRouteRule>,
    #[serde(default)]
    pub parent_refs: Vec<ParentReference>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentReference {
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub section_name: Option<String>,
    #[serde(default)]
    pub port: Option<i64>,
}

impl ParentReference {
    /// Creates a new `ParentReference` referencing a Gateway name.
    pub fn gateway(name: impl Into<String>) -> Self {
        Self {
            group: None,
            kind: None,
            namespace: None,
            name: name.into(),
            section_name: None,
            port: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRouteRule {
    #[serde(default)]
    pub matches: Vec<HttpRouteMatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRouteMatch {
    #[serde(default)]
    pub path: Option<HttpPathMatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpPathMatch {
    /// Gateway API default: `PathPrefix`.
    #[serde(default, rename = "type")]
    pub type_: Option<String>,
    /// Gateway API default: `/`.
    #[serde(default)]
    pub value: Option<String>,
}

/// Computes endpoints for an `HTTPRoute` spec against resolved parent `Gateway` listeners.
///
/// For each route hostname × path and each `parentRefs[]` entry (default kind `Gateway`,
/// default group `gateway.networking.k8s.io`, default namespace = route namespace;
/// honoring `sectionName` and `port`), matching HTTP or HTTPS listeners are picked.
///
/// Emits `https` (with non-default port) for HTTPS listeners, and `http` for HTTP ones;
/// emitting both when both match. If no parent Gateway was resolved, falls back to `http`.
pub fn http_route_endpoints_with_gateways(
    spec: &HttpRouteSpec,
    parents: &[GatewayListeners],
) -> Vec<ResourceEndpoint> {
    let mut out = Collector::default();
    collect_http_route_endpoints_with_gateways(spec, parents, &mut out);
    out.finish().0
}

fn listener_hostname_matches(listener_host: Option<&str>, route_host: &str) -> bool {
    let Some(lh) = listener_host.filter(|h| !h.is_empty()) else {
        return true;
    };
    if lh.eq_ignore_ascii_case(route_host) {
        return true;
    }
    if let Some(suffix) = lh.strip_prefix("*.")
        && let Some((label, rest)) = route_host.split_once('.')
        && !label.is_empty()
        && !label.contains('.')
        && rest.eq_ignore_ascii_case(suffix)
    {
        return true;
    }
    false
}

fn collect_http_route_endpoints_with_gateways(
    spec: &HttpRouteSpec,
    parents: &[GatewayListeners],
    out: &mut Collector,
) {
    let mut paths: Vec<&str> = Vec::new();
    for m in spec.rules.iter().flat_map(|r| r.matches.iter()) {
        let Some(path) = &m.path else {
            paths.push("/");
            continue;
        };
        match path.type_.as_deref().unwrap_or("PathPrefix") {
            "PathPrefix" | "Exact" => {
                if let Some(p) = literal_path(path.value.as_deref()) {
                    paths.push(p);
                }
            }
            _ => {}
        }
    }
    if paths.is_empty() {
        paths.push("/");
    }

    let route_ns = spec
        .namespace
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("default");

    for host in spec.hostnames.iter().filter(|h| !h.is_empty()) {
        for path in &paths {
            let mut matched_listeners = Vec::new();

            for parent_ref in &spec.parent_refs {
                let kind_matches = parent_ref
                    .kind
                    .as_deref()
                    .is_none_or(|k| k.is_empty() || k.eq_ignore_ascii_case("Gateway"));
                if !kind_matches {
                    continue;
                }

                let group_matches = parent_ref
                    .group
                    .as_deref()
                    .is_none_or(|g| g.is_empty() || g == GATEWAY_API_GROUP);
                if !group_matches {
                    continue;
                }

                let target_ns = parent_ref
                    .namespace
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(route_ns);

                let matching_gateways = parents.iter().filter(|gw| {
                    let gw_ns = if gw.namespace.is_empty() {
                        "default"
                    } else {
                        &gw.namespace
                    };
                    gw_ns == target_ns && gw.name == parent_ref.name
                });

                for gw in matching_gateways {
                    for listener in &gw.listeners {
                        let scheme = match listener.protocol.to_ascii_uppercase().as_str() {
                            "HTTP" => "http",
                            "HTTPS" => "https",
                            _ => continue,
                        };

                        if let Some(section_name) =
                            parent_ref.section_name.as_deref().filter(|s| !s.is_empty())
                            && listener.name != section_name
                        {
                            continue;
                        }

                        if let Some(ref_port) = parent_ref.port
                            && listener.port != Some(ref_port)
                        {
                            continue;
                        }

                        if !listener_hostname_matches(listener.hostname.as_deref(), host) {
                            continue;
                        }

                        let port = listener.port.and_then(|p| u16::try_from(p).ok());
                        let source = if listener.name.is_empty() {
                            format!("hostname {host}")
                        } else {
                            format!("listener {}", listener.name)
                        };

                        matched_listeners.push((scheme, port, source));
                    }
                }
            }

            if matched_listeners.is_empty() {
                out.push("http", host, None, path, format!("hostname {host}"));
            } else {
                for (scheme, port, source) in matched_listeners {
                    out.push(scheme, host, port, path, source);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn urls(kind: &str, value: &Value) -> Vec<(String, bool)> {
        let (eps, truncated) = resource_endpoints(kind, value);
        assert!(!truncated);
        eps.into_iter().map(|e| (e.url, e.openable)).collect()
    }

    fn open(url: &str) -> (String, bool) {
        (url.to_owned(), true)
    }

    fn backend() -> Value {
        json!({ "service": { "name": "web", "port": { "number": 80 } } })
    }

    #[test]
    fn ingress_rules_and_paths() {
        let obj = json!({
            "apiVersion": "networking.k8s.io/v1",
            "kind": "Ingress",
            "metadata": { "name": "demo-ingress" },
            "spec": { "rules": [
                { "host": "app.example.com", "http": { "paths": [
                    { "path": "/api", "pathType": "Prefix", "backend": backend() },
                    { "path": "/login", "pathType": "Prefix", "backend": backend() },
                ]}},
                { "host": "other.example.com" },
            ]},
        });
        assert_eq!(
            urls("Ingress", &obj),
            vec![
                open("http://app.example.com/api"),
                open("http://app.example.com/login"),
                open("http://other.example.com/"),
            ]
        );
    }

    #[test]
    fn ingress_tls_hosts_use_https() {
        let obj = json!({
            "apiVersion": "networking.k8s.io/v1",
            "kind": "Ingress",
            "spec": {
                "tls": [{ "hosts": ["secure.example.com"], "secretName": "tls-secret" }],
                "rules": [
                    { "host": "secure.example.com", "http": { "paths": [
                        { "path": "/dashboard", "pathType": "Prefix", "backend": backend() },
                    ]}},
                    { "host": "plain.example.com", "http": { "paths": [
                        { "path": "/", "pathType": "Prefix", "backend": backend() },
                    ]}},
                ],
            },
        });
        assert_eq!(
            urls("Ingress", &obj),
            vec![
                open("https://secure.example.com/dashboard"),
                open("http://plain.example.com/"),
            ]
        );
    }

    #[test]
    fn ingress_multi_host_tls_hostless_rules_regex_paths_and_wildcards() {
        let obj = json!({
            "apiVersion": "networking.k8s.io/v1",
            "kind": "Ingress",
            "spec": {
                "tls": [{ "hosts": ["a.example.com", "b.example.com"] }],
                "rules": [
                    { "http": { "paths": [
                        { "path": "/hostless", "pathType": "Prefix", "backend": backend() },
                    ]}},
                    { "host": "a.example.com" },
                    { "host": "b.example.com", "http": { "paths": [
                        { "path": "/api(/|$)(.*)", "pathType": "ImplementationSpecific", "backend": backend() },
                    ]}},
                    { "host": "*.wild.example.com" },
                ],
            },
        });
        assert_eq!(
            urls("ingresses", &obj),
            vec![
                open("https://a.example.com/"),
                open("https://b.example.com/"),
                ("http://*.wild.example.com/".to_owned(), false),
            ]
        );
    }

    #[test]
    fn ingress_status_addresses_are_not_endpoints() {
        let obj = json!({
            "apiVersion": "networking.k8s.io/v1",
            "kind": "Ingress",
            "spec": {},
            "status": { "loadBalancer": { "ingress": [
                { "ip": "203.0.113.10" },
                { "hostname": "lb.example.com" },
            ]}},
        });
        assert!(urls("Ingress", &obj).is_empty());
    }

    #[test]
    fn gateway_listeners_with_ports_protocols_and_wildcards() {
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "Gateway",
            "spec": {
                "gatewayClassName": "example",
                "listeners": [
                    { "name": "wildcard", "port": 80, "protocol": "HTTP", "hostname": "*.example.com" },
                    { "name": "web", "port": 8080, "protocol": "HTTP", "hostname": "api.example.com" },
                    { "name": "secure", "port": 443, "protocol": "HTTPS", "hostname": "secure.example.com" },
                    { "name": "custom-tls", "port": 8443, "protocol": "TLS", "hostname": "alt.example.com" },
                    { "name": "no-host", "port": 80, "protocol": "HTTP" },
                    { "name": "tcp", "port": 5432, "protocol": "TCP", "hostname": "db.example.com" },
                ],
            },
        });
        assert_eq!(
            urls("Gateway", &obj),
            vec![
                ("http://*.example.com/".to_owned(), false),
                open("http://api.example.com:8080/"),
                open("https://secure.example.com/"),
                open("https://alt.example.com:8443/"),
            ]
        );
    }

    #[test]
    fn gateway_nested_tls_certificate_refs_and_allowed_routes() {
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "Gateway",
            "spec": { "listeners": [
                {
                    "name": "https-first",
                    "tls": {
                        "mode": "Terminate",
                        "certificateRefs": [
                            { "group": "", "kind": "Secret", "name": "tls-secret-1" },
                            { "name": "tls-secret-2" },
                        ],
                    },
                    "allowedRoutes": { "namespaces": {
                        "from": "Selector",
                        "selector": { "matchExpressions": [
                            { "key": "env", "operator": "In", "values": ["prod", "staging"] },
                        ]},
                    }},
                    "hostname": "secure.example.com",
                    "port": 443,
                    "protocol": "HTTPS",
                },
                {
                    "name": "http-second",
                    "allowedRoutes": { "namespaces": { "from": "All" } },
                    "port": 8080,
                    "protocol": "HTTP",
                    "hostname": "api.example.com",
                },
            ]},
        });
        assert_eq!(
            urls("Gateway", &obj),
            vec![
                open("https://secure.example.com/"),
                open("http://api.example.com:8080/"),
            ]
        );
    }

    #[test]
    fn http_route_hostnames_and_path_matches() {
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "HTTPRoute",
            "spec": {
                "hostnames": ["app.example.com", "service.internal.net"],
                "rules": [{ "matches": [
                    {
                        "path": { "type": "PathPrefix", "value": "/v1/api" },
                        "headers": [{ "name": "x-request-path", "value": "/ignored-header-value" }],
                        "queryParams": [{ "name": "redirect", "value": "/ignored-query-value" }],
                    },
                    { "path": { "type": "Exact", "value": "/health" } },
                    { "path": { "type": "RegularExpression", "value": "/re/.*" } },
                ]}],
            },
            "status": { "parents": [{ "conditions": [
                { "type": "ResolvedRefs", "status": "True", "message": "/ignored-status-path" },
            ]}]},
        });
        assert_eq!(
            urls("HTTPRoute", &obj),
            vec![
                open("http://app.example.com/v1/api"),
                open("http://app.example.com/health"),
                open("http://service.internal.net/v1/api"),
                open("http://service.internal.net/health"),
            ]
        );
    }

    #[test]
    fn http_route_without_matches_uses_root_and_without_hostnames_is_empty() {
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "HTTPRoute",
            "spec": {
                "hostnames": ["app.example.com"],
                "rules": [{ "backendRefs": [{ "name": "web", "port": 80 }] }],
            },
        });
        assert_eq!(
            urls("HTTPRoute", &obj),
            vec![open("http://app.example.com/")]
        );

        let hostless = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "HTTPRoute",
            "spec": { "rules": [] },
        });
        assert!(urls("HTTPRoute", &hostless).is_empty());
    }

    #[test]
    fn other_kinds_and_foreign_gateway_groups_are_ignored() {
        assert!(urls("ConfigMap", &json!({ "kind": "ConfigMap", "data": {} })).is_empty());
        assert!(urls("Ingress", &Value::Null).is_empty());
        let foreign = json!({
            "apiVersion": "networking.example.io/v1",
            "kind": "Gateway",
            "spec": { "listeners": [
                { "name": "web", "port": 80, "protocol": "HTTP", "hostname": "app.example.com" },
            ]},
        });
        assert!(urls("Gateway", &foreign).is_empty());
    }

    #[test]
    fn malformed_spec_yields_no_endpoints() {
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "Gateway",
            "spec": { "listeners": "not-a-list" },
        });
        assert!(urls("Gateway", &obj).is_empty());
    }

    #[test]
    fn caps_at_max_endpoints() {
        let hostnames: Vec<String> = (0..MAX_ENDPOINTS + 5)
            .map(|i| format!("h{i}.example.com"))
            .collect();
        let value = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "HTTPRoute",
            "spec": { "hostnames": hostnames },
        });
        let (eps, truncated) = resource_endpoints("HTTPRoute", &value);
        assert_eq!(eps.len(), MAX_ENDPOINTS);
        assert!(truncated);
        assert_eq!(eps[0].url, "http://h0.example.com/");
    }

    #[test]
    fn service_loadbalancer_hostname_openable() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "metadata": { "name": "web-svc" },
            "spec": {
                "type": "LoadBalancer",
                "ports": [
                    { "name": "http", "port": 80, "protocol": "TCP" }
                ],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [
                        { "hostname": "lb.example.com" }
                    ]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://lb.example.com/".to_owned(),
                openable: true,
                source: "loadBalancer lb.example.com port http".to_owned(),
            }]
        );
        // Also verify plural kind "services" works identically
        assert_eq!(resource_endpoints("services", &obj).0, eps);
    }

    #[test]
    fn service_loadbalancer_ip_not_openable() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [
                    { "port": 80 }
                ],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [
                        { "ip": "203.0.113.1" }
                    ]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://203.0.113.1/".to_owned(),
                openable: false,
                source: "loadBalancer 203.0.113.1 port 80".to_owned(),
            }]
        );
    }

    #[test]
    fn service_loadbalancer_ipv6_not_openable() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [{ "port": 80 }],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [{ "ip": "2001:db8::1" }]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://[2001:db8::1]/".to_owned(),
                openable: false,
                source: "loadBalancer 2001:db8::1 port 80".to_owned(),
            }]
        );
    }

    #[test]
    fn service_loadbalancer_https_detection() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [
                    { "name": "secure", "port": 443 },
                    { "name": "alt-tls", "port": 8443 },
                    { "name": "https", "port": 8080 },
                    { "name": "my-https-web", "port": 9000 },
                    { "name": "app-proto", "port": 9001, "appProtocol": "https" },
                    { "name": "proto-upper", "port": 9002, "appProtocol": "HTTPS" },
                    { "name": "plain", "port": 80 },
                    { "name": "custom-http", "port": 8081 },
                ],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [
                        { "hostname": "lb.example.com" }
                    ]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        let urls: Vec<(String, bool, String)> = eps
            .into_iter()
            .map(|e| (e.url, e.openable, e.source))
            .collect();
        assert_eq!(
            urls,
            vec![
                (
                    "https://lb.example.com/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port secure".to_owned()
                ),
                (
                    "https://lb.example.com:8443/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port alt-tls".to_owned()
                ),
                (
                    "https://lb.example.com:8080/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port https".to_owned()
                ),
                (
                    "https://lb.example.com:9000/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port my-https-web".to_owned()
                ),
                (
                    "https://lb.example.com:9001/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port app-proto".to_owned()
                ),
                (
                    "https://lb.example.com:9002/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port proto-upper".to_owned()
                ),
                (
                    "http://lb.example.com/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port plain".to_owned()
                ),
                (
                    "http://lb.example.com:8081/".to_owned(),
                    true,
                    "loadBalancer lb.example.com port custom-http".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn service_loadbalancer_multi_port_and_multi_ingress() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [
                    { "name": "http", "port": 80 },
                    { "name": "https", "port": 443 },
                ],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [
                        { "hostname": "lb1.example.com", "ip": "203.0.113.1" },
                        { "ip": "203.0.113.2" },
                    ]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "http://lb1.example.com/".to_owned(),
                    openable: true,
                    source: "loadBalancer lb1.example.com port http".to_owned(),
                },
                ResourceEndpoint {
                    url: "https://lb1.example.com/".to_owned(),
                    openable: true,
                    source: "loadBalancer lb1.example.com port https".to_owned(),
                },
                ResourceEndpoint {
                    url: "http://203.0.113.2/".to_owned(),
                    openable: false,
                    source: "loadBalancer 203.0.113.2 port http".to_owned(),
                },
                ResourceEndpoint {
                    url: "https://203.0.113.2/".to_owned(),
                    openable: false,
                    source: "loadBalancer 203.0.113.2 port https".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn service_loadbalancer_udp_and_sctp_skipped() {
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [
                    { "name": "dns-tcp", "port": 53, "protocol": "TCP" },
                    { "name": "dns-udp", "port": 53, "protocol": "UDP" },
                    { "name": "sctp-port", "port": 30000, "protocol": "SCTP" },
                    { "name": "default-tcp", "port": 80 },
                ],
            },
            "status": {
                "loadBalancer": {
                    "ingress": [
                        { "hostname": "dns.example.com" }
                    ]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "http://dns.example.com:53/".to_owned(),
                    openable: true,
                    source: "loadBalancer dns.example.com port dns-tcp".to_owned(),
                },
                ResourceEndpoint {
                    url: "http://dns.example.com/".to_owned(),
                    openable: true,
                    source: "loadBalancer dns.example.com port default-tcp".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn service_non_loadbalancer_or_missing_status_yields_no_endpoints() {
        // ClusterIP
        let cluster_ip = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "ClusterIP",
                "ports": [{ "port": 80 }],
            },
            "status": {
                "loadBalancer": { "ingress": [{ "hostname": "lb.example.com" }] }
            }
        });
        assert!(urls("Service", &cluster_ip).is_empty());

        // NodePort
        let node_port = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "NodePort",
                "ports": [{ "port": 80 }],
            },
            "status": {
                "loadBalancer": { "ingress": [{ "hostname": "lb.example.com" }] }
            }
        });
        assert!(urls("Service", &node_port).is_empty());

        // Default type (no type specified)
        let default_type = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "ports": [{ "port": 80 }],
            },
            "status": {
                "loadBalancer": { "ingress": [{ "hostname": "lb.example.com" }] }
            }
        });
        assert!(urls("Service", &default_type).is_empty());

        // Missing status
        let missing_status = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [{ "port": 80 }],
            }
        });
        assert!(urls("Service", &missing_status).is_empty());

        // Empty ingress list
        let empty_ingress = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [{ "port": 80 }],
            },
            "status": { "loadBalancer": { "ingress": [] } }
        });
        assert!(urls("Service", &empty_ingress).is_empty());

        // Ingress with empty hostname/ip
        let empty_host = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [{ "port": 80 }],
            },
            "status": { "loadBalancer": { "ingress": [{ "hostname": "" }] } }
        });
        assert!(urls("Service", &empty_host).is_empty());

        // Foreign API group for Service is ignored
        let foreign_service = json!({
            "apiVersion": "custom.io/v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": [{ "port": 80 }],
            },
            "status": { "loadBalancer": { "ingress": [{ "hostname": "lb.example.com" }] } }
        });
        assert!(urls("Service", &foreign_service).is_empty());
    }

    #[test]
    fn service_loadbalancer_caps_at_max_endpoints() {
        let ports: Vec<Value> = (1..=MAX_ENDPOINTS as i32 + 10)
            .map(|p| json!({ "name": format!("p{p}"), "port": p }))
            .collect();
        let obj = json!({
            "apiVersion": "v1",
            "kind": "Service",
            "spec": {
                "type": "LoadBalancer",
                "ports": ports,
            },
            "status": {
                "loadBalancer": {
                    "ingress": [{ "hostname": "lb.example.com" }]
                }
            }
        });
        let (eps, truncated) = resource_endpoints("Service", &obj);
        assert_eq!(eps.len(), MAX_ENDPOINTS);
        assert!(truncated);
        assert_eq!(eps[0].url, "http://lb.example.com:1/");
    }

    #[test]
    fn http_route_exact_hostname_matching() {
        let parent = GatewayListeners::new(
            "default",
            "prod-gw",
            vec![
                GatewayListener::new("secure", "HTTPS", Some(443), Some("app.example.com")),
                GatewayListener::new("custom-http", "HTTP", Some(8080), Some("api.example.com")),
            ],
        );
        let spec = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into(), "api.example.com".into()],
            parent_refs: vec![ParentReference::gateway("prod-gw")],
            ..Default::default()
        };

        let eps = http_route_endpoints_with_gateways(&spec, &[parent]);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "https://app.example.com/".to_owned(),
                    openable: true,
                    source: "listener secure".to_owned(),
                },
                ResourceEndpoint {
                    url: "http://api.example.com:8080/".to_owned(),
                    openable: true,
                    source: "listener custom-http".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn http_route_wildcard_hostname_matching() {
        let parent = GatewayListeners::new(
            "default",
            "wild-gw",
            vec![GatewayListener::new(
                "wild-tls",
                "HTTPS",
                Some(443),
                Some("*.example.com"),
            )],
        );
        let spec = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec![
                "app.example.com".into(),     // 1 label -> matches wildcard (https)
                "sub.app.example.com".into(), // 2 labels -> no match (fallback http)
                "example.com".into(),         // 0 labels -> no match (fallback http)
                "*.example.com".into(), // equal wildcard -> matches wildcard (https, not openable)
            ],
            parent_refs: vec![ParentReference::gateway("wild-gw")],
            ..Default::default()
        };

        let eps = http_route_endpoints_with_gateways(&spec, &[parent]);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "https://app.example.com/".to_owned(),
                    openable: true,
                    source: "listener wild-tls".to_owned(),
                },
                ResourceEndpoint {
                    url: "http://sub.app.example.com/".to_owned(),
                    openable: true,
                    source: "hostname sub.app.example.com".to_owned(),
                },
                ResourceEndpoint {
                    url: "http://example.com/".to_owned(),
                    openable: true,
                    source: "hostname example.com".to_owned(),
                },
                ResourceEndpoint {
                    url: "https://*.example.com/".to_owned(),
                    openable: false,
                    source: "listener wild-tls".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn http_route_section_name_matching() {
        let parent = GatewayListeners::new(
            "default",
            "my-gw",
            vec![
                GatewayListener::new("http-listener", "HTTP", Some(80), None::<&str>),
                GatewayListener::new("https-listener", "HTTPS", Some(443), None::<&str>),
            ],
        );

        // Section name targeting https-listener
        let spec_https = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "my-gw".into(),
                section_name: Some("https-listener".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps_https =
            http_route_endpoints_with_gateways(&spec_https, std::slice::from_ref(&parent));
        assert_eq!(
            eps_https,
            vec![ResourceEndpoint {
                url: "https://app.example.com/".to_owned(),
                openable: true,
                source: "listener https-listener".to_owned(),
            }]
        );

        // Section name targeting http-listener
        let spec_http = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "my-gw".into(),
                section_name: Some("http-listener".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps_http =
            http_route_endpoints_with_gateways(&spec_http, std::slice::from_ref(&parent));
        assert_eq!(
            eps_http,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "listener http-listener".to_owned(),
            }]
        );

        // Unknown section name falls back to http
        let spec_unknown = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "my-gw".into(),
                section_name: Some("missing-listener".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps_unknown =
            http_route_endpoints_with_gateways(&spec_unknown, std::slice::from_ref(&parent));
        assert_eq!(
            eps_unknown,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );
    }

    #[test]
    fn http_route_port_matching() {
        let parent = GatewayListeners::new(
            "default",
            "port-gw",
            vec![
                GatewayListener::new("http-80", "HTTP", Some(80), None::<&str>),
                GatewayListener::new("http-8080", "HTTP", Some(8080), None::<&str>),
                GatewayListener::new("https-8443", "HTTPS", Some(8443), None::<&str>),
            ],
        );

        // Target port 8080
        let spec_8080 = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "port-gw".into(),
                port: Some(8080),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_8080, std::slice::from_ref(&parent));
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com:8080/".to_owned(),
                openable: true,
                source: "listener http-8080".to_owned(),
            }]
        );

        // Target port 8443
        let spec_8443 = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "port-gw".into(),
                port: Some(8443),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_8443, std::slice::from_ref(&parent));
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "https://app.example.com:8443/".to_owned(),
                openable: true,
                source: "listener https-8443".to_owned(),
            }]
        );

        // Target unknown port falls back to http
        let spec_unknown = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "port-gw".into(),
                port: Some(9999),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_unknown, std::slice::from_ref(&parent));
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );
    }

    #[test]
    fn http_route_cross_namespace_parent_ref() {
        let gw_local = GatewayListeners::new(
            "app-ns",
            "gw-local",
            vec![GatewayListener::new(
                "tls-local",
                "HTTPS",
                Some(443),
                None::<&str>,
            )],
        );
        let gw_infra = GatewayListeners::new(
            "infra-ns",
            "gw-infra",
            vec![GatewayListener::new(
                "tls-infra",
                "HTTPS",
                Some(8443),
                None::<&str>,
            )],
        );
        let parents = vec![gw_local, gw_infra];

        // parentRef with namespace: None defaults to route namespace ("app-ns")
        let spec_local = HttpRouteSpec {
            namespace: Some("app-ns".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "gw-local".into(),
                namespace: None,
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_local, &parents);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "https://app.example.com/".to_owned(),
                openable: true,
                source: "listener tls-local".to_owned(),
            }]
        );

        // Explicit cross-namespace parentRef to infra-ns
        let spec_cross = HttpRouteSpec {
            namespace: Some("app-ns".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "gw-infra".into(),
                namespace: Some("infra-ns".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_cross, &parents);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "https://app.example.com:8443/".to_owned(),
                openable: true,
                source: "listener tls-infra".to_owned(),
            }]
        );

        // Missing namespace for gw-infra looks in app-ns -> not found -> fallback to http
        let spec_wrong_ns = HttpRouteSpec {
            namespace: Some("app-ns".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                name: "gw-infra".into(),
                namespace: None, // defaults to app-ns, but gw-infra is in infra-ns
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_wrong_ns, &parents);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );
    }

    #[test]
    fn http_route_no_parents_fallback_to_http() {
        // Spec without parentRefs
        let spec_empty = HttpRouteSpec {
            hostnames: vec!["app.example.com".into()],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_empty, &[]);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );

        // Spec with parentRefs but empty parents slice
        let spec_with_ref = HttpRouteSpec {
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference::gateway("missing-gw")],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_with_ref, &[]);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );

        // Spec with parentRefs targeting unknown gateway in non-empty parents
        let parent = GatewayListeners::new("default", "other-gw", vec![]);
        let eps = http_route_endpoints_with_gateways(&spec_with_ref, &[parent]);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "http://app.example.com/".to_owned(),
                openable: true,
                source: "hostname app.example.com".to_owned(),
            }]
        );
    }

    #[test]
    fn http_route_both_http_and_https_listeners_match() {
        let parent = GatewayListeners::new(
            "default",
            "dual-gw",
            vec![
                GatewayListener::new("http", "HTTP", Some(80), Some("app.example.com")),
                GatewayListener::new("https", "HTTPS", Some(443), Some("app.example.com")),
            ],
        );
        let spec = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference::gateway("dual-gw")],
            ..Default::default()
        };

        let eps = http_route_endpoints_with_gateways(&spec, &[parent]);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "http://app.example.com/".to_owned(),
                    openable: true,
                    source: "listener http".to_owned(),
                },
                ResourceEndpoint {
                    url: "https://app.example.com/".to_owned(),
                    openable: true,
                    source: "listener https".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn http_route_absent_listener_hostname_matches_all() {
        let parent = GatewayListeners::new(
            "default",
            "catchall-gw",
            vec![GatewayListener::new(
                "tls-all",
                "HTTPS",
                Some(443),
                None::<&str>,
            )],
        );
        let spec = HttpRouteSpec {
            namespace: Some("default".into()),
            hostnames: vec!["service1.example.com".into(), "service2.example.com".into()],
            parent_refs: vec![ParentReference::gateway("catchall-gw")],
            ..Default::default()
        };

        let eps = http_route_endpoints_with_gateways(&spec, &[parent]);
        assert_eq!(
            eps,
            vec![
                ResourceEndpoint {
                    url: "https://service1.example.com/".to_owned(),
                    openable: true,
                    source: "listener tls-all".to_owned(),
                },
                ResourceEndpoint {
                    url: "https://service2.example.com/".to_owned(),
                    openable: true,
                    source: "listener tls-all".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn http_route_group_and_kind_defaults_and_filtering() {
        let parent = GatewayListeners::new(
            "default",
            "prod-gw",
            vec![GatewayListener::new(
                "tls",
                "HTTPS",
                Some(443),
                None::<&str>,
            )],
        );

        // Non-Gateway kind ignored
        let spec_other_kind = HttpRouteSpec {
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                kind: Some("Service".into()),
                name: "prod-gw".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps =
            http_route_endpoints_with_gateways(&spec_other_kind, std::slice::from_ref(&parent));
        assert_eq!(eps[0].url, "http://app.example.com/");

        // Non-Gateway group ignored
        let spec_other_group = HttpRouteSpec {
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                group: Some("other.api.io".into()),
                name: "prod-gw".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps =
            http_route_endpoints_with_gateways(&spec_other_group, std::slice::from_ref(&parent));
        assert_eq!(eps[0].url, "http://app.example.com/");

        // Default group & kind matches
        let spec_valid = HttpRouteSpec {
            hostnames: vec!["app.example.com".into()],
            parent_refs: vec![ParentReference {
                group: None,
                kind: None,
                name: "prod-gw".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let eps = http_route_endpoints_with_gateways(&spec_valid, std::slice::from_ref(&parent));
        assert_eq!(eps[0].url, "https://app.example.com/");
    }

    #[test]
    fn resource_endpoints_with_gateways_full_json_integration() {
        let parent = GatewayListeners::new(
            "prod",
            "cluster-gateway",
            vec![GatewayListener::new(
                "https",
                "HTTPS",
                Some(443),
                Some("api.example.com"),
            )],
        );
        let obj = json!({
            "apiVersion": "gateway.networking.k8s.io/v1",
            "kind": "HTTPRoute",
            "metadata": {
                "name": "api-route",
                "namespace": "prod"
            },
            "spec": {
                "hostnames": ["api.example.com"],
                "parentRefs": [{ "name": "cluster-gateway" }],
                "rules": [{
                    "matches": [{ "path": { "type": "PathPrefix", "value": "/v1" } }]
                }]
            }
        });

        let (eps, truncated) = resource_endpoints_with_gateways("HTTPRoute", &obj, &[parent]);
        assert!(!truncated);
        assert_eq!(
            eps,
            vec![ResourceEndpoint {
                url: "https://api.example.com/v1".to_owned(),
                openable: true,
                source: "listener https".to_owned(),
            }]
        );
    }
}
