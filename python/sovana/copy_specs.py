"""Copy compiled specs into python/sovana data/ before building wheel/sdist."""

from __future__ import annotations

import pathlib
import shutil


def main() -> None:
    sovana_pkg_root = pathlib.Path(__file__).resolve().parent
    repo_root = sovana_pkg_root.parents[1]
    src_pkg = sovana_pkg_root / "src" / "sovana"

    geo_data = src_pkg / "geo_time" / "data"
    kernel_data = src_pkg / "kernel" / "data"
    solver_data = src_pkg / "solver" / "data"
    for d in (geo_data, kernel_data, solver_data):
        d.mkdir(parents=True, exist_ok=True)

    mapping = [
        (
            repo_root / "specs" / "ephemeris" / "ephemeris_1900_2100.bin",
            geo_data / "ephemeris_1900_2100.bin",
        ),
        (
            repo_root / "specs" / "geo" / "vn_bi_temporal_geo.json",
            geo_data / "vn_bi_temporal_geo.json",
        ),
        (
            repo_root / "specs" / "geo" / "vn_tz_regimes.json",
            geo_data / "vn_tz_regimes.json",
        ),
        (
            repo_root / "specs" / "axioms" / "electional.json",
            geo_data / "electional.json",
        ),
        (
            repo_root / "specs" / "axioms" / "nam-phai.json",
            kernel_data / "nam-phai.json",
        ),
        (
            repo_root / "specs" / "axioms" / "toan-thu.json",
            kernel_data / "toan-thu.json",
        ),
        (
            repo_root / "specs" / "axioms" / "bac-phai-phi-tinh.json",
            kernel_data / "bac-phai-phi-tinh.json",
        ),
        (
            repo_root / "specs" / "axioms" / "bazi.json",
            kernel_data / "bazi.json",
        ),
        (
            repo_root / "specs" / "axioms" / "liuyao.json",
            kernel_data / "liuyao.json",
        ),
        (
            repo_root / "specs" / "axioms" / "ziwei-patterns.json",
            kernel_data / "ziwei-patterns.json",
        ),
        (
            repo_root / "specs" / "sample_rules" / "public_rules_50.json",
            solver_data / "public_rules_50.json",
        ),
        (
            repo_root / "specs" / "sample_rules" / "terminology_vi.json",
            solver_data / "terminology_vi.json",
        ),
        (
            repo_root / "specs" / "sample_rules" / "rectification_questions.json",
            solver_data / "rectification_questions.json",
        ),
    ]
    for src, dst in mapping:
        shutil.copy2(src, dst)
        print(f"Copied {src.name} -> {dst}")


if __name__ == "__main__":
    main()
