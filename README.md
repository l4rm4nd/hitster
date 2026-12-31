<!-- Improved compatibility of back to top link: See: https://github.com/othneildrew/Best-README-Template/pull/73 -->
<a id="readme-top"></a>
<!--

<!-- PROJECT SHIELDS -->
<!--
*** I'm using markdown "reference style" links for readability.
*** Reference links are enclosed in brackets [ ] instead of parentheses ( ).
*** See the bottom of this document for the declaration of the reference variables
*** for contributors-url, forks-url, etc. This is an optional, concise syntax you may use.
*** https://www.markdownguide.org/basic-syntax/#reference-style-links
-->
[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![GPLv3 License][license-shield]][license-url]



<!-- PROJECT LOGO -->
<br />
<div align="center">
  <a href="https://github.com/l4rm4nd/hitster">
    <!-- <img src="images/logo.png" alt="Logo" width="80" height="80"> -->
    Hitster on GitHub
  </a>

<h3 align="center">Hitster Online</h3>

  <p align="center">
    An unofficial web-based implementation of the <a href="https://hitstergame.com/">Hitster card game by Koninklijke Jumbo B.V.</a>
    <br />
    Play the classic timeline game or Hitster Bingo with your friends, right in the browser.
    <br />
    <br />
    <a href="https://github.com/l4rm4nd/hitster/releases">Releases</a>
    ·
    <a href="https://github.com/l4rm4nd/hitster/issues/new?labels=bug&template=bug-report---.md">Report Bug</a>
    ·
    <a href="https://github.com/l4rm4nd/hitster/issues/new?labels=enhancement&template=feature-request---.md">Request Feature</a>
  </p>
</div>



<!-- TABLE OF CONTENTS -->
<details>
  <summary>Table of Contents</summary>
  <ol>
    <li>
      <a href="#about-the-project">About The Project</a>
      <ul>
        <li><a href="#about-this-fork">About This Fork</a></li>
        <li><a href="#built-with">Built With</a></li>
      </ul>
    </li>
    <li>
      <a href="#game-modes">Game Modes</a>
      <ul>
        <li><a href="#hitster-bingo">Hitster Bingo</a></li>
        <li><a href="#classic">Classic</a></li>
        <li><a href="#playing-together">Playing Together</a></li>
      </ul>
    </li>
    <li>
      <a href="#getting-started">Getting Started</a>
      <ul>
        <li><a href="#docker">Docker</a></li>
        <ul>
          <li><a href="#launching-a-container">Launching a container</a></li>
          <li><a href="#volumes">Volumes</a></li>
          <li><a href="#docker-compose">Docker Compose</a></li>
        </ul>
        <li><a href="#local">Local</a></li>
        <ul>
          <li><a href="#prerequisites">Prerequisites</a></li>
          <li><a href="#building">Building</a></li>
        </ul>
        <li><a href="#creating-the-hitster-database">Creating the Hitster Database</a></li>
        <li><a href="#creating-an-administrator-account">Creating an Administrator Account</a></li>
        <ul>
          <li><a href="#local">Local</a></li>
          <li><a href="#docker">Docker</a></li>
        </ul>
        <li><a href="#yt-dlp">yt-dlp</a></li>
        <li><a href="#environment-variables">Environment Variables</a></li>
      </ul>
    </li>
    <li><a href="#api">API</a></li>
    <li><a href="#roadmap">Roadmap</a></li>
    <li><a href="#contributing">Contributing</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#contact">Contact</a></li>
  </ol>
</details>



<!-- ABOUT THE PROJECT -->
## About The Project

<!-- [![Product Name Screen Shot][product-screenshot]](https://example.com) -->

Hitster is a music quiz card game developed and released by Koninklijke Jumbo B.V. This project brings it to your browser: a song starts playing, and you and your friends guess its title, artist or release year. You host the server yourself, and nobody needs to register to play.

* two game modes: [Hitster Bingo](#hitster-bingo) and the [classic](#classic) timeline game
* more than 7,000 songs, sorted into packs you can pick from
* online games for everyone on their own device, or local games on a single device
* a user interface for desktops and mobile phones, in English and German
* a hits browser to search songs, and to manage songs and packs if you have the permissions
* a documented REST API

### About This Fork

This project is a fork of [Timtam/hitster](https://github.com/Timtam/hitster), created by Toni Barth. All credit for the original game, the server and the song collection goes to Toni Barth and the contributors of that repository.

This fork has changed so heavily that the changes no longer fit into a pull request for the original project, so it is developed independently. The most important differences are:

* Hitster Bingo as an additional game mode, which is also the default for new games
* a reworked user interface, especially for mobile phones
* hosts can choose their own name, and games can be joined by ID or by sharing a link
* songs are downloaded and processed in parallel, which can be configured
* Docker images for amd64 and arm64 on the GitHub Container Registry, with automated releases

See the [changelog](CHANGELOG.md) and the [releases](https://github.com/l4rm4nd/hitster/releases) for details. Please report problems with this fork [here](https://github.com/l4rm4nd/hitster/issues) and not in the original repository.

### Built With

* [![React][React.js]][React-url]
* [![React-Bootstrap][Bootstrap.com]][Bootstrap-url]
* [Rocket][rocket-url]

... and loads more

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- GAME MODES -->
## Game Modes

You select the mode when creating a game. The host can still change it in the game settings until the game starts. Hitster Bingo can also be played alone, the classic mode needs at least two players.

### Hitster Bingo

Everyone plays at the same time, each on their own card. This is the default mode.

1. Everyone gets a random bingo card with 5x5 boxes, five for each of the five categories.
2. Each round, one player is the DJ and spins the disco ball to pick a category. The DJ role moves on to the next player every round.
3. A song starts playing, and everyone secretly submits an answer. You have 35 seconds by default. There is no time limit in local games. Once the solution is shown, the song keeps playing until the next round starts.
4. The song is revealed. Everyone who is right crosses out one box of that category on their card. The next round starts after everyone did so. If somebody is inactive, the creator of the game can continue without waiting. Everyone else can vote for it after 20 seconds, more than half of the players who are done need to agree. Missing crosses are placed automatically.
5. The first player to complete a row, column or diagonal wins. If several players manage to do so in the same round, they continue until only one of them is right.

| category | what to guess |
| -------- | ------------- |
| Song title | the title of the song |
| Artist | who performs the song. The main artist is enough for collaborations. |
| Exact year | the exact release year |
| 3 years up or down | the release year, you may be off by up to 3 years |
| Decade | the decade the song was released in |

If you hit the exact year in the "3 years up or down" category, you may also remove one cross from the card of an opponent.

All answers are checked automatically. Small typos in titles and artists are fine, and the host can overrule the decision about them.

### Classic

Take turns and sort songs into your own timeline:

1. Everyone starts with one hit card, which shows the title, artist and release year of a song.
2. When it's your turn, a song is played. Guess where it belongs in your timeline: before, between or after the hits you already have.
3. If you are right, you keep the hit. The more hits you collect, the harder it gets to find the right spot.
4. The first player to reach the goal wins, which is 10 hits by default.

There are also tokens. You earn one by naming two additional facts about the song, for example its title and artist. Pay one token to skip a song or to intercept the guess of another player, or three tokens to add a random hit to your timeline right away.

### Playing Together

| visibility | who can join |
| ---------- | ------------ |
| Public | everyone, the game is listed in the lobby |
| Private | everyone who has the link or the game ID |
| Local | everyone plays on the same device, the host adds the other players |

The host can choose a name in the lobby or in the game settings. The browser remembers it for the next game.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- GETTING STARTED -->
## Getting Started

Hitster consists of multiple separate projects:

* a server component deploying a REST API, written in Rust and based on Rocket
* a client application responsible for displaying the game's UI and interacting with the server, written in React and TypeScript
* a cli helper to run some tasks that aren't necessary to have within the server itself

Follow these steps to get a dev environment ready to run the project locally.

### Docker

#### Launching a container

The project is supposed to run inside a Docker container. As such, it holds a Dockerfile which builds the project. Images for amd64 and arm64 are published to the GitHub Container Registry for every release. If you just want to spin it up locally to give it a try, run the following commands with Docker installed:

```sh
touch hitster.sqlite
docker run -p 8000:8000 -e ROCKET_ADDRESS=0.0.0.0 -v ./hitster.sqlite:/hitster.sqlite ghcr.io/l4rm4nd/hitster:latest
```

The database file has to exist before you start the container, see [Creating the hitster database](#creating-the-hitster-database). The first start takes a few minutes, because all songs get imported into the database. Afterwards, the server downloads the songs in the background. You can start playing as soon as enough songs are available.

Multiple tags are available to choose from:

| tag | purpose |
| --- | ------- |
| latest | newest stable version |
| `<major>.<minor>.x` | newest release of a minor version, e.g. 0.1.x |
| `<version>` | a specific release that will not change anymore, e.g. 0.1.0, see the [list of releases](https://github.com/l4rm4nd/hitster/releases) for your possible options |

If you want to build the container for yourself, clone the repository, open a command line and navigate into the project directory, then run the following commands:

```sh
docker build -t hitster .
touch hitster.sqlite
docker run -p 8000:8000 -e ROCKET_ADDRESS=0.0.0.0 -v ./hitster.sqlite:/hitster.sqlite hitster
```

The Hitster application will be accessible on localhost Port 8000 afterwards. Please see below for a <a href="#environment-variables">list of environment variables</a> to further configure the container.

#### Volumes

The Docker container exposes some volumes which you can connect to to persist your data. The following table holds information about the available paths:

| Path | Description |
| ---- | ----------- |
| /hitster.sqlite | the database holding registered user information etc |
| /hits | the folder where downloaded hits are stored |

You can launch a docker container by specifying your volumes like follows:

```sh
touch hitster.sqlite
docker run -v hits:/hits -v ./hitster.sqlite:/hitster.sqlite -e ROCKET_ADDRESS=0.0.0.0 -p 8000:8000 ghcr.io/l4rm4nd/hitster:latest
```

#### Docker Compose

An easier way of launching a Hitster server is by utilizing Docker Compose. Create the database file with `touch hitster.sqlite` first, and replace the example keys with your own random values. You can find an example docker-compose.yml file below:

```yaml
services:
  hitster:
    image: ghcr.io/l4rm4nd/hitster:latest
    ### comment above line and uncomment if you want to build from source
    #build:
    #  context: .
    restart: unless-stopped
    volumes:
      - ./hitster.sqlite:/hitster.sqlite
      - ./hits:/hits
    environment:
      - ROCKET_SECRET_KEY=generate_me_a_secret_key
      - ROCKET_ADDRESS=0.0.0.0
      - ALTCHA_KEY=GENERATE_ME_ANOTHER_SECRET_KEY
    ports:
      - "8000:8000"
```

### Local

Setting up the project locally will requires several tools, which need to be accessible on your PATH environment variable to be called without having to know their exact path. We strictly recommend to stick to a Docker-based development environment instead. Should you want to still go for a local setup, please find the instructions below.

#### Prerequisites

You'll need the following tools to be installed:

* Node.js v24
* Rust: we recommend to install the most recent stable version, that'll most likely be the version we're developing with as well
* FFMpeg: we recommend installing the yt-dlp compatible static builds from [its corresponding GitHub repository](https://github.com/yt-dlp/FFmpeg-Builds)
* [FFMpeg-normalize](https://github.com/slhck/ffmpeg-normalize)
* (optional) [yt-dlp](https://github.com/yt-dlp/yt-dlp). Make sure to <a href="#yt-dlp">check the section on yt-dlp</a> to enable the usage of yt-dlp (disabled by default)

Ensure that everything is working by running the following test commands and ensuring proper output:

```sh
node -v
rustup show
ffmpeg -version
ffmpeg-normalize
yt-dlp -v
```

#### Building

Start by cloning this repository. Open a command line and navigate into the folder of the cloned repository. Afterwards, run those commands to build all components of the Hitster project:

* client:
  ```sh
  cd client
  npm install
  npm run build
  cd ..
  ```
* cli:
  ```sh
  cargo build -p hitster-cli
  ```
* server:
  ```sh
  cargo run
  ```
  
Please note that you'll need to specify a certain set of environment variables when running the application locally in order for it to start. You can find <a href="#environment-variables">the list of environment variables</a> below.
  
### Creating the hitster database

When trying to run the server, you might ask yourself, how do I get this hitster.sqlite file everyone is talking about? You might be seeing errors like these:

```sh
error: error returned from database: (code: 14) unable to open database file
```

The file doesn't exist in that case. With Docker, the same happens if you didn't mount a file, because Docker then creates a directory instead.

All you need to do to fix this is provide an empty file, the server will populate all the necessary database info it needs. To do this, just create an empty text file and call it hitster.sqlite, or if on a Unix-based command line, use:

```sh
touch hitster.sqlite
```

### Creating an administrator account

Chances are high you won't ever need an administrator account, as the game can be played without even registering a user. If you want to create your own packs or hits though, or fix already existing ones, you'll need to have at least one administrator account registered. You can easily do that with the help of the hitster cli tool.

#### Local

When running Hitster locally, run the following command:

```sh
cargo run -p hitster-cli -- users create -a <username>
```

Replace <username\> with the username of choice. You'll be prompted to input a password and your new user will be created. You should be able to login via the web interface and use this account to make changes to the Hitster database.

#### Docker

When running Hitster in Docker, you can run the following command to create a new administrative user:

```sh
docker run -it -v ./hitster.sqlite:/hitster.sqlite --entrypoint /hitster/cli ghcr.io/l4rm4nd/hitster:latest users create -a <username>
```

If running in Docker Compose, the command would look something like this:

```sh
docker compose run --entrypoint /hitster/cli hitster users create -a <username>
```

Replace <username\> with the username of choice. You'll be prompted to input a password and your new user will be created. You should be able to login via the web interface and use this account to make changes to the Hitster database.

### yt-dlp

By default, the Hitster server will try to download songs from YouTube with the help of a rust-native library called rusty_ytdl. This requires less dependencies to be running alongside the Hitster server and thus is preferred when setting up Hitster locally. It however is also less reliable as it runs into YouTube blocking mechanisms more frequently. If you therefore want to use yt-dlp instead, you'll need to build the Hitster server with the yt_dl feature enabled. Navigate into the server directory and run:

```sh
cargo run --features yt_dl
```

This will enable yt-dlp support as a fallback for the rust-native way of downloading songs from YouTube. If you want to skip the native way of downloading alltogether, you can disable default features and just enable the yt_dl feature alone, as follows:

```sh
cargo run --no-default-features --features yt_dl
```

This also is the default within the Docker container.

### Environment Variables

The project can be configured through environment variables. Environment variables can be populated in different ways, depending on how you are running it.

* (local only) by setting them via EXPORT on Linux or SET on Windows, e.g.:
  ```sh
  export DATABASE_URL=sqlite://hitster.sqlite
  ```
* (local only) by specifying them inside a .env file, which will have to be placed inside the server directory of this repository. A file could look like this:
  ```sh
  DATABASE_URL=sqlite://hitster.sqlite
  ```
* (Docker only) handing them to the docker run command via the -e switch, e.g.:
  ```sh
  docker run -e DOWNLOAD_CONCURRENCY=2 -e ROCKET_ADDRESS=0.0.0.0 -v ./hitster.sqlite:/hitster.sqlite -p 8000:8000 ghcr.io/l4rm4nd/hitster:latest
  ```

The following environment variables are available. Required variables are set to default values when running via docker.

| variable | required | meaning |
| -------- | -------- | ------- |
| DATABASE_URL | yes | location of the database file, must be in the format of sqlite://path_to_file.sqlite, /hitster.sqlite in Docker containers by default |
| ALTCHA_KEY | no | a random secret key necessary to generate altcha challenges, it isn't required to run the server, but it'll be required if you're planning to allow user registration and other form submissions |
| CLIENT_DIRECTORY | no | specify the location of the compiled client files, usually not needed in Docker, ./client in local mode |
| DOWNLOAD_DIRECTORY | no | download location of the songs downloaded by the server, /hits in Docker containers by default, ./hits otherwise |
| DOWNLOAD_CONCURRENCY | no | how many songs are downloaded at the same time, 4 by default. Higher values are faster, but also make it more likely to get blocked by YouTube. If that happens, all downloads pause and continue automatically: a single song is tried after one hour, then after three hours, and every six hours from then on. |
| PROCESSING_CONCURRENCY | no | how many songs are converted and normalized at the same time, all CPU cores but one by default |
| HIT_MAX_LENGTH | no | only keep this many seconds of each song, which speeds up processing and saves disk space. The entire song is kept by default. With a limit, songs also stop there when they keep playing after a round. Doesn't affect songs that are already downloaded. |

In addition to those custom environment variables, the server can be further tweaked by populating Rocket-specific environment variables. Some important variables would be ROCKET_ADDRESS to specify the address to bind to the server (it needs to be 0.0.0.0 in Docker, otherwise you can't reach it from outside of the container), as well as ROCKET_PORT to change the port the server is listening on. For a permanently deployed service, we recommend setting the ROCKET_SECRET_KEY environment variable to a randomly generated key, which will allow users to stay logged in even if the server restarts. If the server runs behind a reverse proxy, the proxy needs to set the X-Real-IP header to the address of the client and overwrite any value sent by the client. Otherwise failed logins can't be told apart by address, and somebody guessing the password of an account locks its owner out of logging in as well. Please see the [list of rocket environment variables](https://rocket.rs/guide/v0.5/configuration/) on the rocket website.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- API -->
## API

The server component of this game comes with a REST API that in turn is used by the client to control all aspects of the game and all that comes with it. We're trying our best to keep the REST API properly documented and strongly motivate you to develop alternative game frontends if you're unhappy with the one provided by us.

Every self-hosted instance launches its own Swagger API documentation under the /swagger-ui route, as well as a Rapidoc API documentation under /rapidoc. If you run the server locally, you can find them here:

* Swagger UI: <http://localhost:8000/swagger-ui>
* Rapidoc: <http://localhost:8000/rapidoc>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- ROADMAP -->
## Roadmap

See the [open issues](https://github.com/l4rm4nd/hitster/issues) for a full list of proposed features (and known issues).

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- CONTRIBUTING -->
## Contributing

Contributions are what make the open source community such an amazing place to learn, inspire, and create. Any contributions you make are **greatly appreciated**.

If you have a suggestion that would make this better, please fork the repo and create a pull request. You can also simply open an issue with the tag "enhancement".
Don't forget to give the project a star! Thanks again!

1. Fork the Project
2. Create your Feature Branch (`git checkout -b feature/AmazingFeature`)
3. Commit your Changes (`git commit -m 'feat: add some AmazingFeature'`). Please use [Conventional Commits](https://www.conventionalcommits.org/), as releases are created from them.
4. Push to the Branch (`git push origin feature/AmazingFeature`)
5. Open a Pull Request

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- LICENSE -->
## License

Distributed under the GNU General Public License, version 3. See `LICENSE` for more information. This also applies to the [original project](https://github.com/Timtam/hitster) by Toni Barth, which this fork is based on.

This is an unofficial fan project and not affiliated with Koninklijke Jumbo B.V.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- CONTACT -->
## Contact

Maintainer of this fork: [l4rm4nd](https://github.com/l4rm4nd)

Project Link: <https://github.com/l4rm4nd/hitster>

For questions, bugs and ideas, please [open an issue](https://github.com/l4rm4nd/hitster/issues).

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- MARKDOWN LINKS & IMAGES -->
<!-- https://www.markdownguide.org/basic-syntax/#reference-style-links -->
[contributors-shield]: https://img.shields.io/github/contributors/l4rm4nd/hitster.svg?style=for-the-badge
[contributors-url]: https://github.com/l4rm4nd/hitster/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/l4rm4nd/hitster.svg?style=for-the-badge
[forks-url]: https://github.com/l4rm4nd/hitster/network/members
[stars-shield]: https://img.shields.io/github/stars/l4rm4nd/hitster.svg?style=for-the-badge
[stars-url]: https://github.com/l4rm4nd/hitster/stargazers
[issues-shield]: https://img.shields.io/github/issues/l4rm4nd/hitster.svg?style=for-the-badge
[issues-url]: https://github.com/l4rm4nd/hitster/issues
[license-shield]: https://img.shields.io/github/license/l4rm4nd/hitster.svg?style=for-the-badge
[license-url]: https://github.com/l4rm4nd/hitster/blob/main/LICENSE
[product-screenshot]: images/screenshot.png
[React.js]: https://img.shields.io/badge/React-20232A?style=for-the-badge&logo=react&logoColor=61DAFB
[React-url]: https://reactjs.org/
[Bootstrap.com]: https://img.shields.io/badge/Bootstrap-563D7C?style=for-the-badge&logo=bootstrap&logoColor=white
[Bootstrap-url]: https://getbootstrap.com
[Rocket-url]: https://rocket.rs/
