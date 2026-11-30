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
use serde::Deserialize;
use serde_json::Value;

use crate::api::ResourceEndpoint;
use crate::browser::{audit_safe_input, validate_browser_url};

/// Maximum number of endpoints returned per object.
pub const MAX_ENDPOINTS: usize = 50;

const GATEWAY_API_GROUP: &str = "gateway.networking.k8s.io";

/// Endpoints for `value` (the object's JSON) and whether the list was capped.
///
/// Returns an empty list for kinds other than Service, Ingress, Gateway and HTTPRoute.
pub fn resource_endpoints(kind: &str, value: &Value) -> (Vec<ResourceEndpoint>, bool) {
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
    let gateway_kind = is_gateway_api.then(|| object_kind.to_ascii_lowercase());

    if is_service {
        if let Ok(svc) = serde_json::from_value::<Service>(value.clone()) {
            service_endpoints(&svc, &mut out);
        }
    } else {
        match (is_ingress, gateway_kind.as_deref()) {
            (true, _) => {
                if let Ok(spec) = serde_json::from_value::<IngressSpec>(spec) {
                    ingress_endpoints(&spec, &mut out);
                }
            }
            (false, Some("gateway")) => {
                if let Ok(spec) = serde_json::from_value::<GatewaySpec>(spec) {
                    gateway_endpoints(&spec, &mut out);
                }
            }
            (false, Some("httproute")) => {
                if let Ok(spec) = serde_json::from_value::<HttpRouteSpec>(spec) {
                    http_route_endpoints(&spec, &mut out);
                }
            }
            _ => {}
        }
    }

    out.finish()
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

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GatewaySpec {
    #[serde(default)]
    listeners: Vec<GatewayListener>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GatewayListener {
    #[serde(default)]
    name: String,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    port: Option<i64>,
    #[serde(default)]
    protocol: String,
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

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpRouteSpec {
    #[serde(default)]
    hostnames: Vec<String>,
    #[serde(default)]
    rules: Vec<HttpRouteRule>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpRouteRule {
    #[serde(default)]
    matches: Vec<HttpRouteMatch>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpRouteMatch {
    #[serde(default)]
    path: Option<HttpPathMatch>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpPathMatch {
    /// Gateway API default: `PathPrefix`.
    #[serde(default, rename = "type")]
    type_: Option<String>,
    /// Gateway API default: `/`.
    #[serde(default)]
    value: Option<String>,
}

fn http_route_endpoints(spec: &HttpRouteSpec, out: &mut Collector) {
    // An HTTPRoute does not say which listener (http or https) serves it; the
    // parent Gateway does. Use http and let the server redirect if needed.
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
    for host in spec.hostnames.iter().filter(|h| !h.is_empty()) {
        for path in &paths {
            out.push("http", host, None, path, format!("hostname {host}"));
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
}
