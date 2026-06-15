//! Query rewrites for shortnames vendors don't put literally in their
//! filenames. Ported verbatim from the bash `logi` so behaviour stays the same.

/// Returns the canonical query if `qnorm` is a known alias, else `None`.
pub fn rewrite(qnorm: &str) -> Option<&'static str> {
    Some(match qnorm {
        // AWS branded-number names
        "s3" => "simple storage service",
        "elb" => "elastic load balancing",
        // Cloud-vendor k8s services
        "k8s" => "kubernetes",
        // Azure literally names the file "Kubernetes-Services" (no "Azure")
        "aks" => "kubernetes services",
        // kubectl-style 2-letter shortnames — too ambiguous to leave to
        // initials matching (sa would also match SageMaker AI, cm would match
        // Cloud Map, ns would match Network Security…). Explicit aliasing
        // biases the lookup toward the kubernetes intent.
        "svc" => "service",
        "ds" => "daemon set",
        "sts" => "stateful set",
        "ns" => "namespace",
        "cm" => "config map",
        "sa" => "service account",
        "sc" => "storage class",
        "ep" => "endpoints",
        "netpol" => "network policy",
        _ => return None,
    })
}
