use super::{NETWORK, Names, docker, require, strings};
use crate::ci::env::Env;
use crate::error::{Error, Result};
use std::thread::sleep;
use std::time::Duration;

const DOCKERFILE: &str = "deploy/Dockerfile.db";
const CONTEXT: &str = ".";
const IMAGE: &str = "acloud-ci-db:local";
const READY_ATTEMPTS: u32 = 120;

const SHARED_MEMORY: &str = "512m";

pub fn database_args(names: &Names) -> Vec<String> {
    let data = format!("{}:/var/lib/postgresql/data", names.data);
    strings(&[
        "run",
        "--detach",
        "--name",
        &names.database,
        "--network",
        NETWORK,
        "--shm-size",
        SHARED_MEMORY,
        "--env",
        "POSTGRES_USER=acloud",
        "--env",
        "POSTGRES_DB=acloud",
        "--env",
        "POSTGRES_HOST_AUTH_METHOD=scram-sha-256",
        "--env",
        "POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256",
        "--env",
        "POSTGRES_PASSWORD",
        "--env",
        "PG_MAX_CONNECTIONS=400",
        "--env",
        "PG_MEMORY_MB=1024",
        "--volume",
        &data,
        IMAGE,
        "-c",
        "fsync=off",
    ])
}

pub fn build(env: &Env) -> Result<()> {
    let args = strings(&["build", "--tag", IMAGE, "--file", DOCKERFILE, CONTEXT]);
    require(docker(env, &args)?, "docker build of the database")
}

pub fn start(env: &Env, names: &Names) -> Result<()> {
    let known = env
        .command("docker")
        .args(["network", "inspect", NETWORK])
        .output()?
        .status
        .success();
    if !known {
        let created = docker(env, &strings(&["network", "create", NETWORK]))?;
        require(created, "docker network create")?;
    }
    require(docker(env, &database_args(names))?, "starting PostgreSQL")?;
    for _ in 0..READY_ATTEMPTS {
        let ready = env
            .command("docker")
            .args(["exec", &names.database, "pg_isready", "-q"])
            .args(["-h", "127.0.0.1", "-U", "acloud", "-d", "acloud"])
            .status()?;
        if ready.success() {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    }
    Err(Error::new("PostgreSQL in the container did not get ready"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_database_is_the_published_one_with_vectors() {
        let image = include_str!("../../../../deploy/Dockerfile.db");
        for pin in [
            "postgres:17-alpine@sha256:",
            "PGVECTOR_VERSION=0.8",
            "PGVECTOR_SHA256=",
        ] {
            assert!(image.contains(pin), "{pin}");
        }
        assert!(database_args(&Names::new(7)).contains(&IMAGE.to_owned()));
    }
}
